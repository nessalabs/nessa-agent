use std::path::PathBuf;

use super::website;
use crate::saving::suggested_name;

pub(super) enum DownloadDecision {
    Save(PathBuf),
    Cancel,
}

pub(super) fn suggested_download_name(url: &str) -> String {
    let asked = website(url)
        .ok()
        .and_then(|parsed| {
            parsed
                .path_segments()
                .and_then(|mut parts| parts.next_back())
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "download".to_owned());
    suggested_name(&asked)
}

pub(super) fn decide_download(url: &str, chosen: Option<PathBuf>) -> DownloadDecision {
    if website(url).is_err() {
        return DownloadDecision::Cancel;
    }
    match chosen {
        Some(path) if path.is_absolute() => DownloadDecision::Save(path),
        _ => DownloadDecision::Cancel,
    }
}

pub(super) fn choose_save_path(name: &str) -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        gtk_save(name)
    }
    #[cfg(target_os = "macos")]
    {
        macos_save(name)
    }
    #[cfg(windows)]
    {
        windows_save(name)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = name;
        None
    }
}

#[cfg(target_os = "linux")]
fn gtk_save(name: &str) -> Option<PathBuf> {
    use gtk::prelude::*;
    let dialog = gtk::FileChooserDialog::with_buttons(
        Some("Save"),
        None::<&gtk::Window>,
        gtk::FileChooserAction::Save,
        &[
            ("Cancel", gtk::ResponseType::Cancel),
            ("Save", gtk::ResponseType::Accept),
        ],
    );
    dialog.set_current_name(name);
    dialog.set_do_overwrite_confirmation(true);
    let accepted = dialog.run() == gtk::ResponseType::Accept;
    let path = accepted.then(|| dialog.filename()).flatten();
    dialog.close();
    path.filter(|path| path.is_absolute())
}

#[cfg(target_os = "macos")]
fn macos_save(name: &str) -> Option<PathBuf> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSModalResponseOK, NSSavePanel};
    use objc2_foundation::NSString;
    let main = MainThreadMarker::new()?;
    let panel = NSSavePanel::savePanel(main);
    panel.setNameFieldStringValue(&NSString::from_str(name));
    panel.setCanCreateDirectories(true);
    if panel.runModal() != NSModalResponseOK {
        return None;
    }
    let path = PathBuf::from(panel.URL()?.path()?.to_string());
    path.is_absolute().then_some(path)
}

#[cfg(windows)]
fn windows_save(name: &str) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetSaveFileNameW, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };
    let mut buffer = name
        .encode_utf16()
        .chain(std::iter::repeat(0))
        .take(1024)
        .collect::<Vec<_>>();
    let mut dialog: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.lpstrFile = buffer.as_mut_ptr();
    dialog.nMaxFile = buffer.len() as u32;
    dialog.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST;
    if unsafe { GetSaveFileNameW(&mut dialog) } == 0 {
        return None;
    }
    let end = buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(buffer.len());
    let path = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..end]));
    path.is_absolute().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_prompt_requires_an_absolute_path() {
        let url = "https://example.com/reports/quarter.pdf";
        assert!(matches!(
            decide_download(url, None),
            DownloadDecision::Cancel
        ));
        assert!(matches!(
            decide_download(url, Some(PathBuf::from("quarter.pdf"))),
            DownloadDecision::Cancel
        ));
        let root = if cfg!(windows) {
            PathBuf::from(r"C:\tmp")
        } else {
            PathBuf::from("/tmp")
        };
        let disallowed = root.join("x");
        let allowed = root.join("quarter.pdf");
        assert!(matches!(
            decide_download("javascript:alert(1)", Some(disallowed)),
            DownloadDecision::Cancel
        ));
        match decide_download(url, Some(allowed.clone())) {
            DownloadDecision::Save(path) => assert_eq!(path, allowed),
            DownloadDecision::Cancel => panic!("an absolute save was cancelled"),
        }
        assert_eq!(suggested_download_name(url), "quarter.pdf");
    }
}
