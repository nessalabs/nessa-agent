use base64::{engine::general_purpose::STANDARD, Engine};
use tokio::sync::mpsc::{channel, Receiver};
use wry::WebView;

#[cfg(any(target_os = "linux", target_os = "macos"))]
const WIDTH: f64 = 480.0;

fn data_url(kind: &str, bytes: &[u8]) -> Option<String> {
    (!bytes.is_empty()).then(|| format!("data:image/{kind};base64,{}", STANDARD.encode(bytes)))
}

#[cfg(target_os = "linux")]
pub(super) fn playing_audio(view: &WebView) -> bool {
    use webkit2gtk::WebViewExt;
    use wry::WebViewExtUnix;
    view.webview().is_playing_audio()
}

#[cfg(target_os = "macos")]
pub(super) fn playing_audio(view: &WebView) -> bool {
    use objc2::{msg_send, runtime::NSObjectProtocol, sel};
    use wry::WebViewExtMacOS;
    let view = view.webview();
    if !view.respondsToSelector(sel!(_isPlayingAudio)) {
        return false;
    }
    // SAFETY: WKWebView answers `_isPlayingAudio` with a BOOL and no arguments.
    unsafe { msg_send![&*view, _isPlayingAudio] }
}

#[cfg(windows)]
pub(super) fn playing_audio(view: &WebView) -> bool {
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
pub(super) fn playing_audio(_: &WebView) -> bool {
    false
}

#[cfg(target_os = "linux")]
pub(super) fn take(view: &WebView, full: bool) -> Option<Receiver<String>> {
    use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt};
    use wry::WebViewExtUnix;
    let (sender, receiver) = channel(1);
    view.webview().snapshot(
        SnapshotRegion::Visible,
        SnapshotOptions::NONE,
        None::<&gtk::gio::Cancellable>,
        move |result| {
            if let Some(url) = result.ok().and_then(|surface| png(surface, full)) {
                let _ = sender.try_send(url);
            }
        },
    );
    Some(receiver)
}

#[cfg(target_os = "linux")]
fn png(surface: cairo::Surface, full: bool) -> Option<String> {
    let image = cairo::ImageSurface::try_from(surface).ok()?;
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    if width < 1.0 || height < 1.0 {
        return None;
    }
    if full {
        let mut bytes = Vec::new();
        image.write_to_png(&mut bytes).ok()?;
        return data_url("png", &bytes);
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

pub(super) const SEES_THROUGH: bool = cfg!(target_os = "macos");

#[cfg(target_os = "macos")]
pub(super) fn opaque(view: &WebView, opaque: bool) {
    use objc2_foundation::{ns_string, NSNumber, NSObjectNSKeyValueCoding};
    use wry::WebViewExtMacOS;
    // SAFETY: WKWebView has taken a boolean for `drawsBackground` since macOS 10.12; wry sets the same key.
    unsafe {
        view.webview().setValue_forKey(
            Some(&NSNumber::new_bool(opaque)),
            ns_string!("drawsBackground"),
        );
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn opaque(_: &WebView, _: bool) {}

#[cfg(target_os = "macos")]
pub(super) fn take(view: &WebView, full: bool) -> Option<Receiver<String>> {
    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSImage;
    use objc2_foundation::{NSError, NSNumber};
    use objc2_web_kit::WKSnapshotConfiguration;
    use wry::WebViewExtMacOS;
    let main = MainThreadMarker::new()?;
    let (sender, receiver) = channel(1);
    let configuration = unsafe { WKSnapshotConfiguration::new(main) };
    if !full {
        unsafe { configuration.setSnapshotWidth(Some(&NSNumber::new_f64(WIDTH))) };
    }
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
pub(super) fn take(view: &WebView, _full: bool) -> Option<Receiver<String>> {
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
pub(super) fn take(_: &WebView, _: bool) -> Option<Receiver<String>> {
    None
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
const STRIP_SAMPLES: usize = 64;

#[cfg(target_os = "linux")]
pub(super) fn top_color(view: &WebView) -> Option<Receiver<String>> {
    use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt};
    use wry::WebViewExtUnix;
    let (sender, receiver) = channel(1);
    view.webview().snapshot(
        SnapshotRegion::Visible,
        SnapshotOptions::NONE,
        None::<&gtk::gio::Cancellable>,
        move |result| {
            if let Some(color) = result.ok().and_then(top_row) {
                let _ = sender.try_send(color);
            }
        },
    );
    Some(receiver)
}

#[cfg(target_os = "linux")]
fn top_row(surface: cairo::Surface) -> Option<String> {
    let image = cairo::ImageSurface::try_from(surface).ok()?;
    let width = usize::try_from(image.width()).ok()?;
    let mut row = cairo::ImageSurface::create(cairo::Format::Rgb24, image.width(), 1).ok()?;
    {
        let pen = cairo::Context::new(&row).ok()?;
        pen.set_source_surface(&image, 0.0, 0.0).ok()?;
        pen.paint().ok()?;
    }
    let bytes = row.data().ok()?;
    let pixels: Vec<[u8; 3]> = (0..STRIP_SAMPLES)
        .filter_map(|at| {
            let start = (2 * at + 1) * width / (2 * STRIP_SAMPLES) * 4;
            let pixel = u32::from_ne_bytes(bytes.get(start..start + 4)?.try_into().ok()?);
            let [_, red, green, blue] = pixel.to_be_bytes();
            Some([red, green, blue])
        })
        .collect();
    super::page_color::painted_color(&pixels)
}

#[cfg(target_os = "macos")]
pub(super) fn top_color(view: &WebView) -> Option<Receiver<String>> {
    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSImage;
    use objc2_foundation::{NSError, NSPoint, NSRect, NSSize};
    use objc2_web_kit::WKSnapshotConfiguration;
    use wry::WebViewExtMacOS;
    let main = MainThreadMarker::new()?;
    let (sender, receiver) = channel(1);
    let view = view.webview();
    let strip = NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(view.frame().size.width, 1.0),
    );
    let configuration = unsafe { WKSnapshotConfiguration::new(main) };
    unsafe { configuration.setRect(strip) };
    let done = RcBlock::new(move |image: *mut NSImage, _: *mut NSError| {
        // SAFETY: WebKit passes a live image or null for the call's duration.
        if let Some(color) = unsafe { image.as_ref() }.and_then(top_row) {
            let _ = sender.try_send(color);
        }
    });
    unsafe { view.takeSnapshotWithConfiguration_completionHandler(Some(&configuration), &done) };
    Some(receiver)
}

#[cfg(target_os = "macos")]
fn top_row(image: &objc2_app_kit::NSImage) -> Option<String> {
    use objc2_app_kit::{NSBitmapImageRep, NSColorRenderingIntent, NSColorSpace};
    let tiff = image.TIFFRepresentation()?;
    let bitmap = NSBitmapImageRep::imageRepWithData(&tiff)?
        .bitmapImageRepByConvertingToColorSpace_renderingIntent(
            &NSColorSpace::sRGBColorSpace(),
            NSColorRenderingIntent::Default,
        )?;
    let width = usize::try_from(bitmap.pixelsWide()).ok()?;
    let pixels: Vec<[u8; 3]> = (0..STRIP_SAMPLES)
        .filter_map(|at| {
            let x = isize::try_from((2 * at + 1) * width / (2 * STRIP_SAMPLES)).ok()?;
            let color = bitmap.colorAtX_y(x, 0)?;
            Some(
                [
                    color.redComponent(),
                    color.greenComponent(),
                    color.blueComponent(),
                ]
                .map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8),
            )
        })
        .collect();
    super::page_color::painted_color(&pixels)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub(super) fn top_color(_: &WebView) -> Option<Receiver<String>> {
    None
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::top_row;

    #[test]
    fn the_top_row_answers_and_not_the_page_below_it() {
        let image = cairo::ImageSurface::create(cairo::Format::ARgb32, 300, 40).unwrap();
        {
            let pen = cairo::Context::new(&image).unwrap();
            pen.set_source_rgb(0.0, 0.0, 1.0);
            pen.paint().unwrap();
            pen.set_source_rgb(224.0 / 255.0, 83.0 / 255.0, 55.0 / 255.0);
            pen.rectangle(0.0, 0.0, 300.0, 1.0);
            pen.fill().unwrap();
        }
        assert_eq!(top_row((*image).clone()).as_deref(), Some("#e05337"));
    }
}
