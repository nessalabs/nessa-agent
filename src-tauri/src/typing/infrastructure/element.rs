use std::ffi::c_void;
use std::ptr::{null, NonNull};

use objc2_core_foundation::{
    CFArray, CFBoolean, CFGetTypeID, CFNumber, CFRange, CFRetained, CFString, CFType, CGPoint,
};

use crate::card::domain::Rect;
use crate::typing::domain::Cannot;

const ANSWER_SECONDS: f32 = 1.0;
const POINT_VALUE: u32 = 1;
const SIZE_VALUE: u32 = 2;
const RANGE_VALUE: u32 = 4;
const API_DISABLED: i32 = -25_211;
const CANNOT_COMPLETE: i32 = -25_204;
const PRESS: &str = "AXPress";

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXUIElementCreateApplication(process: i32) -> *mut CFType;
    fn AXUIElementSetMessagingTimeout(element: &CFType, seconds: f32) -> i32;
    fn AXUIElementCopyAttributeValue(
        element: &CFType,
        name: &CFString,
        value: *mut *const CFType,
    ) -> i32;
    fn AXUIElementCopyActionNames(element: &CFType, names: *mut *const CFType) -> i32;
    fn AXUIElementCopyElementAtPosition(
        app: &CFType,
        x: f32,
        y: f32,
        element: *mut *const CFType,
    ) -> i32;
    fn AXUIElementPerformAction(element: &CFType, action: &CFString) -> i32;
    fn AXUIElementSetAttributeValue(element: &CFType, name: &CFString, value: &CFType) -> i32;
    fn AXValueCreate(kind: u32, value: NonNull<c_void>) -> *mut CFType;
    fn AXValueGetValue(value: &CFType, kind: u32, into: NonNull<c_void>) -> u8;
    fn AXValueGetTypeID() -> usize;
}

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn IsSecureEventInputEnabled() -> u8;
}

pub(crate) fn is_secret_typed() -> bool {
    unsafe { IsSecureEventInputEnabled() != 0 }
}

fn read(error: i32) -> Result<bool, Cannot> {
    match error {
        0 => Ok(true),
        API_DISABLED => Err(Cannot::NotAllowed),
        CANNOT_COMPLETE => Err(Cannot::AppSilent),
        _ => Ok(false),
    }
}

fn list(value: CFRetained<CFType>) -> Option<Vec<CFRetained<CFType>>> {
    let list = value.downcast::<CFArray>().ok()?;
    let list = unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(list) };
    Some(list.iter().collect())
}

#[derive(Clone, PartialEq)]
pub(crate) struct Element(CFRetained<CFType>);

unsafe impl Send for Element {}
unsafe impl Sync for Element {}

impl Element {
    fn made(raw: *const CFType) -> Option<Self> {
        let raw = NonNull::new(raw.cast_mut())?;
        Some(Self(unsafe { CFRetained::from_raw(raw) }))
    }

    pub(crate) fn app(process: i32) -> Option<Self> {
        let app = Self::made(unsafe { AXUIElementCreateApplication(process) })?;
        app.answers_soon();
        Some(app)
    }

    fn answers_soon(&self) {
        unsafe { AXUIElementSetMessagingTimeout(&self.0, ANSWER_SECONDS) };
    }

    pub(crate) fn get(&self, name: &str) -> Result<Option<CFRetained<CFType>>, Cannot> {
        let mut value = null();
        let error = unsafe {
            AXUIElementCopyAttributeValue(&self.0, &CFString::from_str(name), &mut value)
        };
        Ok(read(error)?
            .then(|| Self::made(value).map(|made| made.0))
            .flatten())
    }

    pub(crate) fn set(&self, name: &str, value: &CFType) {
        unsafe { AXUIElementSetAttributeValue(&self.0, &CFString::from_str(name), value) };
    }

    pub(crate) fn text(&self, name: &str) -> Result<Option<String>, Cannot> {
        let value = self.get(name)?;
        Ok(value
            .and_then(|value| value.downcast::<CFString>().ok())
            .map(|text| text.to_string()))
    }

    pub(crate) fn number(&self, name: &str) -> Result<Option<i64>, Cannot> {
        let value = self.get(name)?;
        Ok(value
            .and_then(|value| value.downcast::<CFNumber>().ok())
            .and_then(|number| number.as_i64()))
    }

    pub(crate) fn selected(&self) -> Result<Option<CFRange>, Cannot> {
        let Some(value) = self.get("AXSelectedTextRange")? else {
            return Ok(None);
        };
        if CFGetTypeID(Some(&value)) != unsafe { AXValueGetTypeID() } {
            return Ok(None);
        }
        let mut range = CFRange {
            location: 0,
            length: 0,
        };
        let is_read =
            unsafe { AXValueGetValue(&value, RANGE_VALUE, NonNull::from(&mut range).cast()) };
        Ok((is_read != 0).then_some(range))
    }

    pub(crate) fn select(&self, mut range: CFRange) {
        let value = unsafe { AXValueCreate(RANGE_VALUE, NonNull::from(&mut range).cast()) };
        if let Some(value) = Self::made(value) {
            self.set("AXSelectedTextRange", &value.0);
        }
    }

    pub(crate) fn keyboard(process: i32) -> Result<Option<Self>, Cannot> {
        let Some(app) = Self::app(process) else {
            return Ok(None);
        };
        let focused = app.get("AXFocusedUIElement")?.map(Self);
        if let Some(focused) = &focused {
            focused.answers_soon();
        }
        Ok(focused)
    }

    pub(crate) fn at(process: i32, x: f64, y: f64) -> Result<Option<Self>, Cannot> {
        let Some(app) = Self::app(process) else {
            return Ok(None);
        };
        let mut found = null();
        let error =
            unsafe { AXUIElementCopyElementAtPosition(&app.0, x as f32, y as f32, &mut found) };
        let element = read(error)?.then(|| Self::made(found)).flatten();
        Ok(element.inspect(Self::answers_soon))
    }

    fn near(&self, value: CFRetained<CFType>) -> Option<Self> {
        let is_element = CFGetTypeID(Some(&value)) == CFGetTypeID(Some(&self.0));
        let element = is_element.then_some(Self(value))?;
        element.answers_soon();
        Some(element)
    }

    pub(crate) fn parent(&self) -> Result<Option<Self>, Cannot> {
        let parent = self.get("AXParent")?;
        Ok(parent.and_then(|parent| self.near(parent)))
    }

    pub(crate) fn named_by(&self) -> Result<Option<Self>, Cannot> {
        let title = self.get("AXTitleUIElement")?;
        Ok(title.and_then(|title| self.near(title)))
    }

    pub(crate) fn children(&self, most: usize) -> Result<Vec<Self>, Cannot> {
        let children = self.get("AXChildren")?.and_then(list).unwrap_or_default();
        let near = children.into_iter().take(most);
        Ok(near.filter_map(|child| self.near(child)).collect())
    }

    pub(crate) fn can_be_pressed(&self) -> Result<bool, Cannot> {
        let mut names = null();
        let error = unsafe { AXUIElementCopyActionNames(&self.0, &mut names) };
        if !read(error)? {
            return Ok(false);
        }
        let names = Self::made(names).and_then(|names| list(names.0));
        Ok(names.unwrap_or_default().into_iter().any(|name| {
            name.downcast::<CFString>()
                .is_ok_and(|name| name.to_string() == PRESS)
        }))
    }

    pub(crate) fn press(&self) -> i32 {
        unsafe { AXUIElementPerformAction(&self.0, &CFString::from_str(PRESS)) }
    }

    pub(crate) fn is_true(&self, name: &str) -> Result<Option<bool>, Cannot> {
        let value = self.get(name)?;
        Ok(value
            .and_then(|value| value.downcast::<CFBoolean>().ok())
            .map(|value| value.as_bool()))
    }

    fn pair(&self, name: &str, kind: u32) -> Result<Option<(f64, f64)>, Cannot> {
        let Some(value) = self.get(name)? else {
            return Ok(None);
        };
        if CFGetTypeID(Some(&value)) != unsafe { AXValueGetTypeID() } {
            return Ok(None);
        }
        let mut pair = CGPoint { x: 0.0, y: 0.0 };
        let is_read = unsafe { AXValueGetValue(&value, kind, NonNull::from(&mut pair).cast()) };
        Ok((is_read != 0).then_some((pair.x, pair.y)))
    }

    pub(crate) fn frame(&self) -> Result<Option<Rect>, Cannot> {
        let corner = self.pair("AXPosition", POINT_VALUE)?;
        let size = self.pair("AXSize", SIZE_VALUE)?;
        Ok(corner.zip(size).map(|((x, y), (width, height))| Rect {
            x,
            y,
            width,
            height,
        }))
    }
}
