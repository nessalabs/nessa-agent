use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{define_class, msg_send, AllocAnyThread, DefinedClass, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession,
    NSDraggingSource, NSEvent, NSEventModifierFlags, NSEventType, NSImage, NSWindow, NSWorkspace,
};
use objc2_foundation::{
    MainThreadMarker, NSArray, NSData, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize,
    NSString, NSURL,
};
use tauri::{AppHandle, Manager};

use crate::permission_grant::application::{bundle_of, DragFailure, DragListener, GuideDrag};
use crate::permission_grant::infrastructure::surface::GUIDE_LABEL;
use crate::platform::primary_height;
use nessa_permission_grant_core::{DragPicture, Holder, Point};

const ICON_SIZE: f64 = 64.0;

pub(crate) struct DragIvars {
    listener: Box<dyn DragListener>,
    primary_height: f64,
    ended: Cell<bool>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NessaPermissionDragSource"]
    #[ivars = DragIvars]
    pub(crate) struct DragSource;

    unsafe impl NSObjectProtocol for DragSource {}

    unsafe impl NSDraggingSource for DragSource {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn operations(
            &self,
            _session: &NSDraggingSession,
            _context: NSDraggingContext,
        ) -> NSDragOperation {
            NSDragOperation::Copy | NSDragOperation::Link | NSDragOperation::Generic
        }

        #[unsafe(method(draggingSession:movedToPoint:))]
        fn moved(&self, _session: &NSDraggingSession, point: NSPoint) {
            self.ivars().listener.moved(self.top_left(point));
        }

        #[unsafe(method(draggingSession:endedAtPoint:operation:))]
        fn ended(&self, _session: &NSDraggingSession, point: NSPoint, operation: NSDragOperation) {
            if !self.ivars().ended.replace(true) {
                let accepted_at = (!operation.is_empty()).then(|| self.top_left(point));
                self.ivars().listener.ended(accepted_at);
            }
        }
    }
);

impl DragSource {
    fn new(
        marker: MainThreadMarker,
        listener: Box<dyn DragListener>,
        primary_height: f64,
    ) -> Retained<Self> {
        let this = Self::alloc(marker).set_ivars(DragIvars {
            listener,
            primary_height,
            ended: Cell::new(false),
        });
        unsafe { msg_send![super(this), init] }
    }

    fn top_left(&self, point: NSPoint) -> Point {
        Point {
            x: point.x,
            y: self.ivars().primary_height - point.y,
        }
    }
}

thread_local! {
    static ACTIVE: RefCell<Option<Retained<DragSource>>> = const { RefCell::new(None) };
}

pub(crate) struct NativeDrag {
    app: AppHandle,
    bundle: Option<PathBuf>,
}

impl NativeDrag {
    pub(crate) fn new(app: AppHandle, bundle: Option<PathBuf>) -> Self {
        Self { app, bundle }
    }
}

impl GuideDrag for NativeDrag {
    fn start(
        &self,
        holder: Holder,
        listener: Box<dyn DragListener>,
        picture: Option<&DragPicture>,
    ) -> Result<(), DragFailure> {
        let bundle = self
            .bundle
            .as_deref()
            .and_then(|nessa| bundle_of(holder, nessa))
            .ok_or(DragFailure::NoAppBundle)?;
        let path = bundle.to_str().ok_or(DragFailure::NoAppBundle)?;
        let marker = MainThreadMarker::new().ok_or(DragFailure::NoGuideWindow)?;
        let window = self
            .app
            .get_webview_window(GUIDE_LABEL)
            .ok_or(DragFailure::NoGuideWindow)?;
        let handle = window.ns_window().map_err(|_| DragFailure::NoGuideWindow)?;
        let native =
            unsafe { handle.cast::<NSWindow>().as_ref() }.ok_or(DragFailure::NoGuideWindow)?;
        let view = native.contentView().ok_or(DragFailure::NoGuideWindow)?;
        let height = primary_height(marker).ok_or(DragFailure::NoGuideWindow)?;

        let path = NSString::from_str(path);
        let url = NSURL::fileURLWithPath(&path);
        let location = native.mouseLocationOutsideOfEventStream();
        let held = view.convertPoint_fromView(location, None);
        let flipped = view.isFlipped();
        let (image, frame) = picture
            .and_then(|picture| {
                let image = picture_image(picture, held, flipped);
                if image.is_none() {
                    tracing::warn!(
                        "permission guide drag picture unreadable; dragging the app icon"
                    );
                }
                image
            })
            .unwrap_or_else(|| icon_image(&path, held));
        let item = NSDraggingItem::initWithPasteboardWriter(
            NSDraggingItem::alloc(),
            ProtocolObject::from_ref(&*url),
        );
        unsafe {
            item.setDraggingFrame_contents(frame, Some(&image));
        }
        let timestamp = NSApplication::sharedApplication(marker)
            .currentEvent()
            .map(|event| event.timestamp())
            .unwrap_or(0.0);
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            NSEventType::LeftMouseDragged,
            location,
            NSEventModifierFlags::empty(),
            timestamp,
            native.windowNumber(),
            None,
            0,
            1,
            1.0,
        )
        .ok_or(DragFailure::NoGuideWindow)?;
        let source = DragSource::new(marker, listener, height);
        let items = NSArray::from_retained_slice(&[item]);
        let session: Option<Retained<NSDraggingSession>> = unsafe {
            msg_send![
                &*view,
                beginDraggingSessionWithItems: &*items,
                event: &*event,
                source: ProtocolObject::<dyn NSDraggingSource>::from_ref(&*source),
            ]
        };
        if session.is_none() {
            return Err(DragFailure::EarlierDragUnfinished);
        }
        ACTIVE.with(|active| active.replace(Some(source)));
        Ok(())
    }
}

fn picture_image(
    picture: &DragPicture,
    held: NSPoint,
    flipped: bool,
) -> Option<(Retained<NSImage>, NSRect)> {
    let data = NSData::with_bytes(picture.png());
    let image = NSImage::initWithData(NSImage::alloc(), &data)?;
    image.setSize(NSSize::new(picture.width(), picture.height()));
    let frame = NSRect::new(
        NSPoint::new(
            held.x - picture.grab().x,
            if flipped {
                held.y - picture.grab().y
            } else {
                held.y - (picture.height() - picture.grab().y)
            },
        ),
        NSSize::new(picture.width(), picture.height()),
    );
    Some((image, frame))
}

fn icon_image(path: &NSString, held: NSPoint) -> (Retained<NSImage>, NSRect) {
    let icon = NSWorkspace::sharedWorkspace().iconForFile(path);
    icon.setSize(NSSize::new(ICON_SIZE, ICON_SIZE));
    let frame = NSRect::new(
        NSPoint::new(held.x - ICON_SIZE / 2.0, held.y - ICON_SIZE / 2.0),
        NSSize::new(ICON_SIZE, ICON_SIZE),
    );
    (icon, frame)
}
