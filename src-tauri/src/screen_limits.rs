pub const MAX_CLICK_NAME_CHARS: usize = 80;
pub const MAX_PICTURE_BYTES: usize = 2000000;
#[cfg(any(test, target_os = "macos"))]
pub const MAX_FIELD_NAME_CHARS: usize = 200;
pub const MAX_READ_CHARS: usize = 8192;
