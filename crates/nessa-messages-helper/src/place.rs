use std::path::{Path, PathBuf};

use crate::Asker;

pub const SERVER_COPIES: &str = "Library/Application Support/Nessa/gateway-runtimes";

const SERVER: &str = "nessa";
const PACKED_RUNTIME: &str = "Contents/Resources/runtime";
const EXECUTABLE: &str = "Contents/MacOS/Nessa";

pub fn executable_of(app: &Path) -> PathBuf {
    app.join(EXECUTABLE)
}

pub fn app_holding(runtime: &Path) -> Option<&Path> {
    runtime
        .ancestors()
        .nth(3)
        .filter(|app| app.extension().is_some_and(|kind| kind == "app"))
        .filter(|app| app.join(PACKED_RUNTIME) == runtime)
}

pub fn is_nessas_server(Asker { own, home, asker }: Asker<'_>) -> bool {
    let packed = own.ancestors().nth(3).map(|app| app.join(PACKED_RUNTIME));
    let copies = home.join(SERVER_COPIES);
    asker.file_name().is_some_and(|name| name == SERVER)
        && asker.parent().is_some_and(|runtime| {
            packed.as_deref() == Some(runtime) || runtime.ancestors().nth(2) == Some(&copies)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_messages_019_only_nessas_own_server_may_ask_it() {
        let app = Path::new("/Applications/Nessa.app");
        let asks = |asker: &str| {
            is_nessas_server(Asker {
                own: &executable_of(app),
                home: Path::new("/Users/me"),
                asker: Path::new(asker),
            })
        };
        let copies = format!("/Users/me/{SERVER_COPIES}");
        assert!(asks(
            "/Applications/Nessa.app/Contents/Resources/runtime/nessa"
        ));
        assert!(asks(&format!("{copies}/so.nessa.gateway.prod/ab/nessa")));
        for other in [
            "/bin/zsh".to_owned(),
            "/tmp/nessa".to_owned(),
            "/Applications/Nessa.app/Contents/Resources/runtime/node".to_owned(),
            format!("{copies}/so.nessa.gateway.prod/ab/node"),
            format!("{copies}/nessa"),
            format!("/Users/other/{SERVER_COPIES}/so.nessa.gateway.prod/ab/nessa"),
        ] {
            assert!(!asks(&other), "{other}");
        }
    }

    #[test]
    fn spec_messages_015_the_app_that_holds_the_server_is_the_one_it_asks() {
        let app = |runtime: &'static str| app_holding(Path::new(runtime));
        let packed = app("/Applications/Nessa.app/Contents/Resources/runtime");
        assert_eq!(packed, Some(Path::new("/Applications/Nessa.app")));
        assert_eq!(app("/work/nessa-agent/src-tauri/runtime"), None);
        assert_eq!(app("/Applications/Nessa.app/runtime"), None);
    }
}
