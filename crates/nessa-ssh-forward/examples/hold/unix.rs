use nessa_ssh_forward::domain::SshAlias;
use nessa_ssh_forward::infrastructure::{
    ForwardSpec, ForwardView, HeldForward, SshProgram, STOP_WITHIN,
};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::Arc;

fn line(view: &ForwardView) -> String {
    format!(
        "{{\"forward\":{},\"seq\":{},\"gatewayId\":{:?},\"alias\":{:?},\"port\":{},\"phase\":{:?},\"generation\":{},\"fails\":{},\"detail\":{}}}",
        view.forward,
        view.seq,
        view.gateway_id,
        view.alias,
        view.address.port(),
        view.phase.word(),
        view.generation,
        view.fails,
        view.detail
            .as_ref()
            .map_or("null".to_owned(), |detail| format!("{detail:?}")),
    )
}

pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| {
        args.iter()
            .position(|arg| arg == name)
            .and_then(|at| args.get(at + 1))
            .cloned()
    };
    let spec = ForwardSpec {
        program: SshProgram {
            program: value("--ssh").unwrap_or_else(|| "ssh".into()).into(),
            path: None,
        },
        alias: SshAlias::parse(&value("--alias").expect("--alias")).expect("an ssh alias"),
        gateway_id: value("--gateway-id").expect("--gateway-id"),
        port: value("--port").and_then(|port| port.parse().ok()),
        socket_dir: PathBuf::from(value("--dir").expect("--dir")),
        stop_within: STOP_WITHIN,
    };
    let forward = HeldForward::hold(
        spec,
        Arc::new(|view: &ForwardView| {
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "{}", line(view));
            let _ = out.flush();
        }),
    )
    .expect("the listener binds");
    println!("{}", line(&forward.view()));
    let mut commands = std::io::stdin().lock().lines();
    for command in commands.by_ref() {
        match command.as_deref().map(str::trim) {
            Ok("retry") => forward.retry(),
            Ok("remove") | Err(_) => break,
            _ => {}
        }
    }
    forward.remove();
    let removed = forward.wait_removed(STOP_WITHIN + std::time::Duration::from_secs(3));
    println!("{{\"removed\":{removed}}}");
    for command in commands {
        if command.map_or(true, |text| text.trim() == "exit") {
            break;
        }
    }
}
