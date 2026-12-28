use std::path::Path;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSString, NSURLContentTypeKey, NSURL};
use objc2_uniform_type_identifiers::UTType;

use super::system::{settled, ContentTypes};

pub struct SystemTypes;

impl ContentTypes for SystemTypes {
    fn of(&self, path: &Path) -> String {
        let Some(text) = path.to_str() else {
            return String::new();
        };
        let url = NSURL::fileURLWithPath(&NSString::from_str(text));

        let mut found: Option<Retained<AnyObject>> = None;
        // SAFETY: `NSURLContentTypeKey` is documented to answer with a
        let asked = unsafe { url.getResourceValue_forKey_error(&mut found, NSURLContentTypeKey) };
        if asked.is_err() {
            return String::new();
        }
        let Some(found) = found else {
            return String::new();
        };
        let Ok(kind) = found.downcast::<UTType>() else {
            return String::new();
        };
        let Some(name) = kind.preferredMIMEType() else {
            return String::new();
        };

        settled(&name.to_string())
    }
}
