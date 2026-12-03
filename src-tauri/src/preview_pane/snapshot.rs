//! A small picture of a browser child's page for its tab's card, and whether
//! the page is playing sound. Each platform's web view takes the picture on
//! the UI thread and reports it later; the command waits for it off-thread.

use base64::{engine::general_purpose::STANDARD, Engine};
use tokio::sync::mpsc::{channel, Receiver};
use wry::WebView;

/// The card shows the picture at most this many logical pixels wide.
#[cfg(any(target_os = "linux", target_os = "macos"))]
const WIDTH: f64 = 480.0;

fn data_url(kind: &str, bytes: &[u8]) -> Option<String> {
    (!bytes.is_empty()).then(|| format!("data:image/{kind};base64,{}", STANDARD.encode(bytes)))
}

/// Whether the whole web view, its frames included, is playing sound, as the
/// platform last reported it. macOS answers asynchronously, so its answer
/// lands here and the next read reports it.
#[derive(Default)]
pub(super) struct Sound {
    #[cfg(target_os = "macos")]
    heard: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

#[cfg(target_os = "linux")]
pub(super) fn playing_audio(view: &WebView, _: &Sound) -> bool {
    use webkit2gtk::WebViewExt;
    use wry::WebViewExtUnix;
    view.webview().is_playing_audio()
}

#[cfg(target_os = "macos")]
pub(super) fn playing_audio(view: &WebView, sound: &Sound) -> bool {
    use block2::RcBlock;
    use objc2_web_kit::WKMediaPlaybackState;
    use std::sync::atomic::Ordering;
    use wry::WebViewExtMacOS;
    let heard = sound.heard.clone();
    let done = RcBlock::new(move |state: WKMediaPlaybackState| {
        heard.store(state == WKMediaPlaybackState::Playing, Ordering::Relaxed);
    });
    unsafe {
        view.webview()
            .requestMediaPlaybackStateWithCompletionHandler(&done)
    };
    sound.heard.load(Ordering::Relaxed)
}

#[cfg(windows)]
pub(super) fn playing_audio(view: &WebView, _: &Sound) -> bool {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
    use windows_core::{Interface, BOOL};
    use wry::WebViewExtWindows;
    let Ok(view) = view.webview().cast::<ICoreWebView2_8>() else {
        return false;
    };
    let mut playing = BOOL(0);
    unsafe { view.IsDocumentPlayingAudio(&mut playing) }.is_ok() && playing.as_bool()
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
pub(super) fn playing_audio(_: &WebView, _: &Sound) -> bool {
    false
}

#[cfg(target_os = "linux")]
pub(super) fn take(view: &WebView) -> Option<Receiver<String>> {
    use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt};
    use wry::WebViewExtUnix;
    let (sender, receiver) = channel(1);
    view.webview().snapshot(
        SnapshotRegion::Visible,
        SnapshotOptions::NONE,
        None::<&gtk::gio::Cancellable>,
        move |result| {
            if let Some(url) = result.ok().and_then(png) {
                let _ = sender.try_send(url);
            }
        },
    );
    Some(receiver)
}

#[cfg(target_os = "linux")]
fn png(surface: cairo::Surface) -> Option<String> {
    let image = cairo::ImageSurface::try_from(surface).ok()?;
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    if width < 1.0 || height < 1.0 {
        return None;
    }
    let scale = (WIDTH / width).min(1.0);
    let small = cairo::ImageSurface::create(
        cairo::Format::Rgb24,
        (width * scale).round().max(1.0) as i32,
        (height * scale).round().max(1.0) as i32,
    )
    .ok()?;
    {
        let pen = cairo::Context::new(&small).ok()?;
        pen.scale(scale, scale);
        pen.set_source_surface(&image, 0.0, 0.0).ok()?;
        pen.paint().ok()?;
    }
    let mut bytes = Vec::new();
    small.write_to_png(&mut bytes).ok()?;
    data_url("png", &bytes)
}

#[cfg(target_os = "macos")]
pub(super) fn take(view: &WebView) -> Option<Receiver<String>> {
    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSImage;
    use objc2_foundation::{NSError, NSNumber};
    use objc2_web_kit::WKSnapshotConfiguration;
    use wry::WebViewExtMacOS;
    let main = MainThreadMarker::new()?;
    let (sender, receiver) = channel(1);
    let configuration = unsafe { WKSnapshotConfiguration::new(main) };
    unsafe { configuration.setSnapshotWidth(Some(&NSNumber::new_f64(WIDTH))) };
    let done = RcBlock::new(move |image: *mut NSImage, _: *mut NSError| {
        // SAFETY: WebKit passes a live image or null for the call's duration.
        if let Some(url) = unsafe { image.as_ref() }.and_then(jpeg) {
            let _ = sender.try_send(url);
        }
    });
    unsafe {
        view.webview()
            .takeSnapshotWithConfiguration_completionHandler(Some(&configuration), &done)
    };
    Some(receiver)
}

#[cfg(target_os = "macos")]
fn jpeg(image: &objc2_app_kit::NSImage) -> Option<String> {
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
    use objc2_foundation::NSDictionary;
    let tiff = image.TIFFRepresentation()?;
    let bitmap = NSBitmapImageRep::imageRepWithData(&tiff)?;
    let bytes = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::JPEG, &NSDictionary::new())
    }?;
    data_url("jpeg", &bytes.to_vec())
}

#[cfg(windows)]
pub(super) fn take(view: &WebView) -> Option<Receiver<String>> {
    use webview2_com::{
        CapturePreviewCompletedHandler,
        Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG,
    };
    use windows::Win32::System::Com::IStream;
    use windows_core::Interface;
    use wry::WebViewExtWindows;
    // SAFETY: an empty memory stream, owned by the IStream wrapper from here.
    let raw = unsafe { windows_sys::Win32::UI::Shell::SHCreateMemStream(std::ptr::null(), 0) };
    if raw.is_null() {
        return None;
    }
    let stream = unsafe { IStream::from_raw(raw) };
    let (sender, receiver) = channel(1);
    let written = stream.clone();
    let done = CapturePreviewCompletedHandler::create(Box::new(move |result| {
        if result.is_ok() {
            if let Some(url) = read_jpeg(&written) {
                let _ = sender.try_send(url);
            }
        }
        Ok(())
    }));
    unsafe {
        view.webview().CapturePreview(
            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG,
            &stream,
            &done,
        )
    }
    .ok()?;
    Some(receiver)
}

#[cfg(windows)]
fn read_jpeg(stream: &windows::Win32::System::Com::IStream) -> Option<String> {
    use windows::Win32::System::Com::STREAM_SEEK_SET;
    unsafe { stream.Seek(0, STREAM_SEEK_SET, None) }.ok()?;
    let mut bytes = Vec::new();
    let mut chunk = vec![0u8; 64 << 10];
    loop {
        let mut read = 0u32;
        unsafe {
            stream.Read(
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                Some(&mut read),
            )
        }
        .ok()
        .ok()?;
        if read == 0 || bytes.len() > super::PICTURE_LIMIT {
            break;
        }
        bytes.extend_from_slice(&chunk[..read as usize]);
    }
    data_url("jpeg", &bytes)
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
pub(super) fn take(_: &WebView) -> Option<Receiver<String>> {
    None
}
