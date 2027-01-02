use std::io;
use std::sync::mpsc;
use std::thread;

use tauri::AppHandle;

pub(crate) fn from_any_thread(app: AppHandle) -> io::Result<impl Fn() + Send + Sync + 'static> {
    let (wake, asked) = mpsc::channel::<()>();
    thread::Builder::new()
        .name("browser-wake".to_owned())
        .spawn(move || {
            while asked.recv().is_ok() {
                while asked.try_recv().is_ok() {}
                if app.run_on_main_thread(|| {}).is_err() {
                    return;
                }
            }
        })?;
    Ok(move || {
        let _ = wake.send(());
    })
}
