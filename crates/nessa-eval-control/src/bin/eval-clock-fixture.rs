#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use nessa_timer::clock;
use std::{io::Write, path::PathBuf, time::Duration};

const HOUR: Duration = Duration::from_secs(3600);

fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

fn main() -> std::process::ExitCode {
    let Some(folder) = std::env::var_os("NESSA_EVAL_CONTROL").map(PathBuf::from) else {
        eprintln!("NESSA_EVAL_CONTROL is not set");
        return std::process::ExitCode::FAILURE;
    };
    let process = std::env::var("NESSA_EVAL_PROCESS").unwrap_or_else(|_| "fixture".to_owned());
    let _running = match nessa_eval_control::start(&folder, &process) {
        Ok(running) => running,
        Err(error) => {
            eprintln!("{error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("{error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    runtime.block_on(async {
        let started = clock::now();
        let wall = clock::wall_now();
        let mut ticks = clock::interval(HOUR);
        ticks.tick().await;
        say("ready");
        let sleeping = clock::sleep(HOUR);
        tokio::pin!(sleeping);
        let mut woke = false;
        loop {
            tokio::select! {
                () = &mut sleeping, if !woke => {
                    woke = true;
                    say(&format!("woke {}", (clock::now() - started).as_secs()));
                }
                due = ticks.tick() => {
                    let moved = clock::wall_now().duration_since(wall).unwrap_or_default();
                    say(&format!("tick {} wall {}", (due - started).as_secs(), moved.as_secs()));
                }
            }
        }
    })
}
