use std::cell::Cell;
use std::ptr::NonNull;
use std::sync::Arc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::{autoreleasepool, Retained};
use objc2::AnyThread;
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSImageCompressionFactor, NSWorkspace,
};
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventType, CGImage,
    CGMouseButton, CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess,
};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSNumber};
use objc2_screen_capture_kit::{
    SCContentFilter, SCDisplay, SCScreenshotManager, SCShareableContent, SCStreamConfiguration,
};
use tokio::sync::oneshot;

use super::HeldNow;
use crate::ask::application::{Picture, PictureOf, ScreenCamera, Takes};
use crate::ask::domain::{AskKeys, Modifiers, NoPicture};
use crate::card::domain::Point;
use crate::host_log;

const LONGEST_SIDE: f64 = 2_048.0;
const JPEG_QUALITY: f64 = 0.82;
const ANSWER_TIMEOUT: Duration = Duration::from_secs(10);

fn voice_over_owns(keys: AskKeys) -> bool {
    keys == AskKeys::ControlOption && NSWorkspace::sharedWorkspace().isVoiceOverEnabled()
}

pub(crate) fn down() -> Modifiers {
    let flags = CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState);
    Modifiers {
        control: flags.contains(CGEventFlags::MaskControl),
        option: flags.contains(CGEventFlags::MaskAlternate),
        shift: flags.contains(CGEventFlags::MaskShift),
        command: flags.contains(CGEventFlags::MaskCommand),
    }
}

pub(crate) fn presses() -> u32 {
    CGEventSource::counter_for_event_type(
        CGEventSourceStateID::CombinedSessionState,
        CGEventType::KeyDown,
    )
}

pub(crate) fn is_pressed() -> bool {
    CGEventSource::button_state(
        CGEventSourceStateID::CombinedSessionState,
        CGMouseButton::Left,
    )
}

pub(super) fn held(keys: AskKeys) -> HeldNow {
    autoreleasepool(|_| {
        let down = down();
        let is_taken = down.control && down.option && voice_over_owns(keys);
        HeldNow {
            down: if is_taken { Modifiers::default() } else { down },
            presses: presses(),
        }
    })
}

pub struct ScreenCaptureKit;

type Answer = oneshot::Sender<Picture>;

fn not_taken(what: &str, error: *mut NSError) -> NoPicture {
    let reason = unsafe { error.as_ref() }.map_or_else(String::new, |error| {
        error.localizedDescription().to_string()
    });
    host_log::warn(format!("no picture of the screen, {what}: {reason}"));
    NoPicture::Failed
}

fn holds(frame: CGRect, at: CGPoint) -> bool {
    at.x >= frame.origin.x
        && at.y >= frame.origin.y
        && at.x < frame.origin.x + frame.size.width
        && at.y < frame.origin.y + frame.size.height
}

pub(crate) fn pointer() -> Option<Point> {
    let CGPoint { x, y } = CGEvent::new(None).map(|event| CGEvent::location(Some(&event)))?;
    Some(Point { x, y })
}

fn display_at(
    content: &SCShareableContent,
    pointer: Option<CGPoint>,
) -> Option<Retained<SCDisplay>> {
    let displays = unsafe { content.displays() };
    pointer
        .and_then(|at| {
            displays
                .iter()
                .find(|display| holds(unsafe { display.frame() }, at))
        })
        .or_else(|| displays.firstObject())
}

fn jpeg(image: &CGImage) -> Option<Arc<[u8]>> {
    let drawn = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), image);
    let quality = NSNumber::new_f64(JPEG_QUALITY);
    let properties =
        NSDictionary::from_slices(&[unsafe { NSImageCompressionFactor }], &[quality.as_ref()]);
    let bytes = unsafe {
        drawn.representationUsingType_properties(NSBitmapImageFileType::JPEG, &properties)
    }?;
    Some(Arc::from(bytes.to_vec()))
}

fn capture(content: &SCShareableContent, pointer: Option<CGPoint>, of: PictureOf, answer: Answer) {
    let Some(display) = display_at(content, pointer) else {
        let _ = answer.send(Err(not_taken("no display", std::ptr::null_mut())));
        return;
    };
    let own = i32::try_from(std::process::id()).unwrap_or_default();
    let ours: Vec<_> = unsafe { content.applications() }
        .iter()
        .filter(|each| of == PictureOf::OtherApps && unsafe { each.processID() } == own)
        .collect();
    let filter = unsafe {
        SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(
            SCContentFilter::alloc(),
            &display,
            &NSArray::from_retained_slice(&ours),
            &NSArray::new(),
        )
    };
    let size = unsafe { display.frame() }.size;
    let scale = (LONGEST_SIDE / size.width.max(size.height).max(1.0)).min(2.0);
    let configuration = unsafe { SCStreamConfiguration::new() };
    unsafe {
        configuration.setWidth((size.width * scale).round() as usize);
        configuration.setHeight((size.height * scale).round() as usize);
        configuration.setShowsCursor(true);
    }
    let answer = Cell::new(Some(answer));
    let taken = RcBlock::new(move |image: *mut CGImage, error: *mut NSError| {
        let Some(answer) = answer.take() else { return };
        let picture = match unsafe { image.as_ref() } {
            Some(image) => jpeg(image).ok_or(NoPicture::Failed),
            None => Err(not_taken("not captured", error)),
        };
        let _ = answer.send(picture);
    });
    unsafe {
        SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
            &filter,
            &configuration,
            Some(&taken),
        );
    }
}

impl ScreenCamera for ScreenCaptureKit {
    fn may_take(&self) -> bool {
        CGPreflightScreenCaptureAccess() || CGRequestScreenCaptureAccess()
    }

    fn pointer(&self) -> Option<Point> {
        pointer()
    }

    fn take(&self, pointer: Option<Point>, of: PictureOf) -> Takes {
        let pointer = pointer.map(|Point { x, y }| CGPoint { x, y });
        let (answer, answered) = oneshot::channel();
        let answer = Cell::new(Some(answer));
        let found = RcBlock::new(
            move |content: *mut SCShareableContent, error: *mut NSError| {
                let Some(answer) = answer.take() else { return };
                match NonNull::new(content) {
                    Some(content) => capture(unsafe { content.as_ref() }, pointer, of, answer),
                    None => {
                        let _ = answer.send(Err(not_taken("nothing to capture", error)));
                    }
                }
            },
        );
        unsafe {
            SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
                false, true, &found,
            );
        }
        Box::pin(async move {
            nessa_timer::clock::timeout(ANSWER_TIMEOUT, answered)
                .await
                .ok()
                .and_then(Result::ok)
                .unwrap_or(Err(NoPicture::Failed))
        })
    }
}
