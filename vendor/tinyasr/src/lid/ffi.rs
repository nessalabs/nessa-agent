
#![allow(unsafe_code)]

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::lid::{Mode, Model};

pub struct Handle {
    model: Model,
    names: Vec<Vec<u8>>,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tinylid_load(data: *const u8, len: usize) -> *mut Handle {
    if data.is_null() {
        return core::ptr::null_mut();
    }
    let bytes = unsafe { core::slice::from_raw_parts(data, len) };
    match Model::from_bytes(bytes) {
        Ok(model) => {
            let names = model.languages().iter().map(|l| l.bytes().chain([0]).collect()).collect();
            Box::into_raw(Box::new(Handle { model, names }))
        }
        Err(_) => core::ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tinylid_free(h: *mut Handle) {
    if !h.is_null() {
        drop(unsafe { Box::from_raw(h) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tinylid_num_languages(h: *const Handle) -> u32 {
    unsafe { h.as_ref() }.map_or(0, |h| h.names.len() as u32)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tinylid_language(h: *const Handle, i: u32) -> *const u8 {
    unsafe { h.as_ref() }.and_then(|h| h.names.get(i as usize)).map_or(core::ptr::null(), |n| n.as_ptr())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tinylid_set_threads(h: *mut Handle, threads: u32) {
    let Some(h) = (unsafe { h.as_mut() }) else { return };
    #[cfg(feature = "std")]
    h.model.set_threads(threads as usize);
    #[cfg(not(feature = "std"))]
    let _ = (h, threads);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tinylid_set_parallel_for(h: *mut Handle, f: Option<crate::ffi::ParallelFor>, user: *mut core::ffi::c_void, threads: u32) {
    let Some(h) = (unsafe { h.as_mut() }) else { return };
    #[cfg(feature = "std")]
    {
        let Some(f) = f else {
            h.model.set_threads(1);
            return;
        };
        let user = User(user);
        h.model.set_parallel_for(threads as usize, move |n, task: &(dyn Fn(usize) + Sync)| {
            unsafe extern "C" fn tramp(ctx: *mut core::ffi::c_void, i: usize) {
                // SAFETY: ctx is the `&task` below, alive until the host's parallel-for returns.
                let task = unsafe { &*(ctx as *const &(dyn Fn(usize) + Sync)) };
                task(i);
            }
            let ctx = &task as *const &(dyn Fn(usize) + Sync) as *mut core::ffi::c_void;
            // SAFETY: the host's function, with its pointer; it returns only when every task has run.
            unsafe { f(user.get(), n, tramp, ctx) };
        });
    }
    #[cfg(not(feature = "std"))]
    let _ = (h, f, user, threads);
}

#[cfg(feature = "std")]
struct User(*mut core::ffi::c_void);
// SAFETY: the host promises its parallel-for may be called from any thread (tinylid.h).
#[cfg(feature = "std")]
unsafe impl Send for User {}
#[cfg(feature = "std")]
unsafe impl Sync for User {}

#[cfg(feature = "std")]
impl User {
    fn get(&self) -> *mut core::ffi::c_void {
        self.0
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tinylid_set_vad(h: *mut Handle, data: *const u8, len: usize) -> i32 {
    let Some(h) = (unsafe { h.as_mut() }) else { return -1 };
    if data.is_null() {
        return -1;
    }
    match h.model.set_vad(unsafe { core::slice::from_raw_parts(data, len) }) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tinylid_speech(h: *const Handle, audio: *const f32, n: usize, out: *mut f32) -> i64 {
    let Some(h) = (unsafe { h.as_ref() }) else { return -1 };
    if audio.is_null() || out.is_null() {
        return -1;
    }
    let audio = unsafe { core::slice::from_raw_parts(audio, n) };
    let Some(ranges) = h.model.speech_ranges(audio) else { return -1 };
    let out = unsafe { core::slice::from_raw_parts_mut(out, n) };
    let mut at = 0;
    for (s, e) in ranges {
        out[at..at + e - s].copy_from_slice(&audio[s..e]);
        at += e - s;
    }
    at as i64
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tinylid_predict(
    h: *const Handle,
    audio: *const f32,
    n: usize,
    sample_rate: u32,
    exact: i32,
    probs_out: *mut f32,
) -> i32 {
    unsafe { predict(h, audio, n, sample_rate, exact, probs_out, false) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tinylid_predict_parallel(
    h: *const Handle,
    audio: *const f32,
    n: usize,
    sample_rate: u32,
    exact: i32,
    probs_out: *mut f32,
) -> i32 {
    unsafe { predict(h, audio, n, sample_rate, exact, probs_out, true) }
}

unsafe fn predict(h: *const Handle, audio: *const f32, n: usize, sample_rate: u32, exact: i32, probs_out: *mut f32, parallel: bool) -> i32 {
    let Some(h) = (unsafe { h.as_ref() }) else { return -1 };
    if audio.is_null() || probs_out.is_null() || !(sample_rate == crate::lid::SAMPLE_RATE || crate::lid::RATES.contains(&sample_rate)) {
        return -1;
    }
    let audio = unsafe { core::slice::from_raw_parts(audio, n) };
    let mode = if exact != 0 { Mode::Exact } else { Mode::Fast };
    let probs = if parallel {
        h.model.predict_resampled_parallel(audio, sample_rate, mode)
    } else {
        h.model.predict_resampled(audio, sample_rate, mode)
    };
    unsafe { core::slice::from_raw_parts_mut(probs_out, probs.len()) }.copy_from_slice(&probs);
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tinylid_restrict(h: *const Handle, probs: *const f32, langs: *const core::ffi::c_char, out: *mut f32) -> i32 {
    let Some(h) = (unsafe { h.as_ref() }) else { return -1 };
    if probs.is_null() || out.is_null() {
        return -1;
    }
    let n = h.names.len();
    let p = unsafe { core::slice::from_raw_parts(probs, n) }.to_vec();
    let list = if langs.is_null() { "" } else { unsafe { core::ffi::CStr::from_ptr(langs) }.to_str().unwrap_or("") };
    let allowed: Vec<&str> = list.split(',').map(str::trim).filter(|c| !c.is_empty()).collect();
    let r = h.model.restrict(&p, &allowed);
    unsafe { core::slice::from_raw_parts_mut(out, n) }.copy_from_slice(&r[..n]);
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tinylid_detect(
    h: *const Handle,
    audio: *const f32,
    n: usize,
    candidates: *const core::ffi::c_char,
    lang_out: *mut core::ffi::c_char,
    lang_len: usize,
    p_out: *mut f32,
) -> i32 {
    if lang_out.is_null() || lang_len == 0 {
        return -1;
    }
    unsafe { *lang_out = 0 };
    let Some(h) = (unsafe { h.as_ref() }) else { return -1 };
    if audio.is_null() {
        return -1;
    }
    let audio = unsafe { core::slice::from_raw_parts(audio, n) };
    let list = if candidates.is_null() { Ok("") } else { unsafe { core::ffi::CStr::from_ptr(candidates) }.to_str() };
    let Ok(list) = list else { return -1 };
    let list: Vec<&str> = list.split(',').map(str::trim).filter(|c| !c.is_empty()).collect();
    let Some((lang, p)) = h.model.detect(audio, &list) else { return 0 };
    if lang.len() >= lang_len {
        return -1;
    }
    unsafe {
        core::ptr::copy_nonoverlapping(lang.as_ptr(), lang_out as *mut u8, lang.len());
        *lang_out.add(lang.len()) = 0;
        if !p_out.is_null() {
            *p_out = p;
        }
    }
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tinylid_log_mel(h: *const Handle, audio: *const f32, n: usize, sample_rate: u32, out: *mut f32) -> i32 {
    let Some(h) = (unsafe { h.as_ref() }) else { return -1 };
    if audio.is_null() || out.is_null() || !(sample_rate == crate::lid::SAMPLE_RATE || crate::lid::RATES.contains(&sample_rate)) {
        return -1;
    }
    let audio = unsafe { core::slice::from_raw_parts(audio, n) };
    let audio = crate::lid::resample(crate::lid::first_30s(audio, sample_rate), sample_rate, crate::lid::SAMPLE_RATE);
    let mel = h.model.log_mel_30s(&audio);
    unsafe { core::slice::from_raw_parts_mut(out, mel.len()) }.copy_from_slice(&mel);
    0
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn tinylid_alloc(len: usize) -> *mut u8 {
    match layout(len) {
        Some(l) => unsafe { alloc::alloc::alloc(l) },
        None => core::ptr::null_mut(),
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tinylid_dealloc(p: *mut u8, len: usize) {
    if let (false, Some(l)) = (p.is_null(), layout(len)) {
        unsafe { alloc::alloc::dealloc(p, l) };
    }
}

#[cfg(target_arch = "wasm32")]
fn layout(len: usize) -> Option<core::alloc::Layout> {
    core::alloc::Layout::from_size_align(len.max(1), 16).ok()
}
