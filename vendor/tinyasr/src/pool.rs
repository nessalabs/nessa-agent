
use alloc::vec::Vec;

pub fn zeros(n: usize) -> Vec<f32> {
    if let Some(mut v) = imp::take(n) {
        v.clear();
        v.resize(n, 0.0);
        return v;
    }
    alloc::vec![0.0; n]
}

pub fn any(n: usize) -> Vec<f32> {
    if let Some(mut v) = imp::take(n) {
        v.resize(n, 0.0);
        return v;
    }
    alloc::vec![0.0; n]
}

pub fn copy(x: &[f32]) -> Vec<f32> {
    if let Some(mut v) = imp::take(x.len()) {
        v.clear();
        v.extend_from_slice(x);
        return v;
    }
    x.to_vec()
}

pub fn zeros_i8(n: usize) -> Vec<i8> {
    if let Some(mut v) = imp::take_i8(n) {
        v.clear();
        v.resize(n, 0);
        return v;
    }
    alloc::vec![0; n]
}

pub fn any_i8(n: usize) -> Vec<i8> {
    if let Some(mut v) = imp::take_i8(n) {
        v.resize(n, 0);
        return v;
    }
    alloc::vec![0; n]
}

pub use imp::{clear, give, give_i8};

#[cfg(feature = "std")]
mod imp {
    use std::sync::Mutex;

    const MIN: usize = 4096;
    const CAP: usize = 3 << 20;

    struct Pool {
        free: Vec<Vec<f32>>,
        kept: usize,
        free_i8: Vec<Vec<i8>>,
        kept_i8: usize,
    }

    static POOL: Mutex<Pool> = Mutex::new(Pool { free: Vec::new(), kept: 0, free_i8: Vec::new(), kept_i8: 0 });

    fn lock() -> std::sync::MutexGuard<'static, Pool> {
        POOL.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn take(n: usize) -> Option<Vec<f32>> {
        if n < MIN {
            return None;
        }
        let mut p = lock();
        let i = (0..p.free.len()).filter(|&i| (n..=2 * n).contains(&p.free[i].capacity())).min_by_key(|&i| p.free[i].capacity())?;
        let v = p.free.swap_remove(i);
        p.kept -= v.capacity();
        Some(v)
    }

    pub fn give(v: Vec<f32>) {
        let c = v.capacity();
        if c < MIN {
            return;
        }
        let mut p = lock();
        if p.kept + c <= CAP {
            p.kept += c;
            p.free.push(v);
        }
    }

    pub fn take_i8(n: usize) -> Option<Vec<i8>> {
        if n < MIN {
            return None;
        }
        let mut p = lock();
        let i = (0..p.free_i8.len()).filter(|&i| (n..=2 * n).contains(&p.free_i8[i].capacity())).min_by_key(|&i| p.free_i8[i].capacity())?;
        let v = p.free_i8.swap_remove(i);
        p.kept_i8 -= v.capacity();
        Some(v)
    }

    pub fn give_i8(v: Vec<i8>) {
        let c = v.capacity();
        if c < MIN {
            return;
        }
        let mut p = lock();
        if p.kept_i8 + c <= CAP {
            p.kept_i8 += c;
            p.free_i8.push(v);
        }
    }

    pub fn clear() {
        let (free, free_i8) = {
            let mut p = lock();
            p.kept = 0;
            p.kept_i8 = 0;
            (core::mem::take(&mut p.free), core::mem::take(&mut p.free_i8))
        };
        drop(free);
        drop(free_i8);
    }
}

#[cfg(not(feature = "std"))]
mod imp {
    use alloc::vec::Vec;

    pub fn take(_: usize) -> Option<Vec<f32>> {
        None
    }

    pub fn give(_: Vec<f32>) {}

    pub fn take_i8(_: usize) -> Option<Vec<i8>> {
        None
    }

    pub fn give_i8(_: Vec<i8>) {}

    pub fn clear() {}
}
