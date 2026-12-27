pub fn prepare() {
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_some() {
        return;
    }
    let has_drm = std::path::Path::new("/dev/dri/card0").exists()
        || std::path::Path::new("/dev/dri/renderD128").exists();
    if has_drm {
        return;
    }
    // SAFETY: called from `main` before any other threads exist.
    unsafe {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
}
