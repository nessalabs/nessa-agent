
#[cfg(feature = "std")]
pub use imp::*;

pub const MIN_WORK: usize = 1 << 19;

pub fn block_rows(rows: usize, max: usize) -> usize {
    let t = threads();
    if t < 2 {
        return max;
    }
    rows.div_ceil(4 * t).div_ceil(8).saturating_mul(8).clamp(16, max)
}

#[cfg(feature = "std")]
mod imp {
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
    use std::sync::{Arc, Condvar, Mutex};

    const WAKE0: u64 = 20_000;
    const SPIN: u32 = 20_000;

    fn spin_for(ns: u64, timed: bool, mut done: impl FnMut() -> bool) -> bool {
        if timed {
            let t = std::time::Instant::now();
            loop {
                for _ in 0..32 {
                    if done() {
                        return true;
                    }
                    core::hint::spin_loop();
                }
                if t.elapsed().as_nanos() as u64 >= ns {
                    return done();
                }
            }
        }
        for _ in 0..SPIN {
            if done() {
                return true;
            }
            core::hint::spin_loop();
        }
        done()
    }

    fn timed_spin() -> bool {
        cfg!(target_arch = "x86_64") || one_clock()
    }

    #[cfg(any(target_os = "linux", target_os = "android"))]
    fn one_clock() -> bool {
        let read = |p: &str| std::fs::read_to_string(p).ok();
        let Some(cpus) = read("/proc/thread-self/status").and_then(|s| s.lines().find_map(|l| l.strip_prefix("Cpus_allowed_list:")).and_then(cpu_list)) else {
            return false;
        };
        let mut first = None;
        for c in cpus {
            let Some(policy) = read(&format!("/sys/devices/system/cpu/cpu{c}/cpufreq/related_cpus")).and_then(|s| cpu_list(&s)) else {
                return false;
            };
            if *first.get_or_insert_with(|| policy.clone()) != policy {
                return false;
            }
        }
        first.is_some()
    }

    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    fn one_clock() -> bool {
        false
    }

    #[cfg_attr(not(any(target_os = "linux", target_os = "android", test)), allow(dead_code))]
    fn cpu_list(s: &str) -> Option<Vec<usize>> {
        let mut v = Vec::new();
        for part in s.split(|c: char| c == ',' || c.is_whitespace()).filter(|p| !p.is_empty()) {
            let (a, b) = part.split_once('-').unwrap_or((part, part));
            let (a, b) = (a.trim().parse::<usize>().ok()?, b.trim().parse::<usize>().ok()?);
            if b < a || b - a > 4096 {
                return None;
            }
            v.extend(a..=b);
        }
        Some(v)
    }

    pub type ParallelFor = Box<dyn Fn(usize, &(dyn Fn(usize) + Sync)) + Send + Sync>;

    pub enum Exec {
        Pool(Pool),
        Host(ParallelFor, usize),
    }

    impl Exec {
        fn threads(&self) -> usize {
            match self {
                Exec::Pool(p) => p.threads,
                Exec::Host(_, t) => *t,
            }
        }
    }

    thread_local! {
        static CUR: RefCell<Option<Arc<Exec>>> = const { RefCell::new(None) };
    }

    fn swap(e: Option<Arc<Exec>>) -> Option<Arc<Exec>> {
        CUR.with(|c| c.replace(e))
    }

    struct Restore(Option<Arc<Exec>>);

    impl Drop for Restore {
        fn drop(&mut self) {
            swap(self.0.take());
        }
    }

    pub fn enter<R>(exec: Option<&Arc<Exec>>, body: impl FnOnce() -> R) -> R {
        let _r = Restore(swap(exec.cloned()));
        body()
    }

    pub fn serial<R>(body: impl FnOnce() -> R) -> R {
        let _r = Restore(swap(None));
        body()
    }

    pub fn threads() -> usize {
        CUR.with(|c| c.borrow().as_ref().map_or(1, |e| e.threads()))
    }

    pub fn run(n: usize, f: &(dyn Fn(usize) + Sync)) {
        let ex = if n > 1 { CUR.with(|c| c.borrow().clone()) } else { None };
        let Some(ex) = ex.filter(|e| e.threads() > 1) else {
            (0..n).for_each(f);
            return;
        };
        let _r = Restore(swap(None));
        match &*ex {
            Exec::Pool(p) => p.run(n, f),
            Exec::Host(h, _) => h(n, f),
        }
    }

    pub fn chunks_mut<T: Send>(out: &mut [T], len: usize, work: usize, f: impl Fn(usize, &mut [T]) + Sync) {
        if work < super::MIN_WORK || out.len() <= len || threads() < 2 {
            out.chunks_mut(len.max(1)).enumerate().for_each(|(i, c)| f(i, c));
            return;
        }
        let parts: Vec<Mutex<&mut [T]>> = out.chunks_mut(len.max(1)).map(Mutex::new).collect();
        run(parts.len(), &|i| f(i, &mut parts[i].lock().unwrap_or_else(|e| e.into_inner())));
    }

    pub fn map<T: Send>(n: usize, work: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
        if work < super::MIN_WORK || n < 2 || threads() < 2 {
            return (0..n).map(f).collect();
        }
        let slots: Vec<Mutex<Option<T>>> = (0..n).map(|_| Mutex::new(None)).collect();
        run(n, &|i| *slots[i].lock().unwrap_or_else(|e| e.into_inner()) = Some(f(i)));
        slots.into_iter().map(|s| s.into_inner().unwrap_or_else(|e| e.into_inner()).expect("every task ran")).collect()
    }


    pub struct Pool {
        threads: usize,
        sh: Arc<Shared>,
        started: AtomicBool,
        workers: Mutex<Vec<std::thread::JoinHandle<()>>>,
        busy: Mutex<()>,
    }

    struct Shared {
        st: Mutex<State>,
        wake: Condvar,
        done: Condvar,
        epoch: AtomicU64,
        active: AtomicUsize,
        sleeping: AtomicUsize,
        done_waiting: AtomicBool,
        panicked: AtomicBool,
        t0: std::time::Instant,
        posted: AtomicU64,
        wake_ns: AtomicU64,
        timed: AtomicBool,
    }

    #[derive(Default)]
    struct State {
        job: Option<Job>,
        epoch: u64,
        active: usize,
        quit: bool,
        panicked: bool,
    }

    #[derive(Clone, Copy)]
    struct Job {
        f: *const (dyn Fn(usize) + Sync),
        next: *const std::sync::atomic::AtomicUsize,
        n: usize,
    }

    // SAFETY: the pointees are Sync (a Sync closure, an atomic) and outlive every use (`Pool::run`).
    #[allow(unsafe_code)]
    unsafe impl Send for Job {}

    impl Pool {
        pub fn new(threads: usize) -> Pool {
            Pool {
                threads: threads.max(1),
                sh: Arc::new(Shared {
                    st: Mutex::new(State::default()),
                    wake: Condvar::new(),
                    done: Condvar::new(),
                    epoch: AtomicU64::new(0),
                    active: AtomicUsize::new(0),
                    sleeping: AtomicUsize::new(0),
                    done_waiting: AtomicBool::new(false),
                    panicked: AtomicBool::new(false),
                    t0: std::time::Instant::now(),
                    posted: AtomicU64::new(0),
                    wake_ns: AtomicU64::new(WAKE0),
                    timed: AtomicBool::new(cfg!(target_arch = "x86_64")),
                }),
                started: AtomicBool::new(false),
                workers: Mutex::new(Vec::new()),
                busy: Mutex::new(()),
            }
        }

        fn lock(&self) -> std::sync::MutexGuard<'_, State> {
            self.sh.st.lock().unwrap_or_else(|e| e.into_inner())
        }

        #[allow(unsafe_code)]
        fn run(&self, n: usize, f: &(dyn Fn(usize) + Sync)) {
            let Ok(_busy) = self.busy.try_lock() else {
                (0..n).for_each(f);
                return;
            };
            if !self.started.load(Ordering::Acquire) {
                self.start();
            }
            let next = AtomicUsize::new(0);
            // SAFETY: only the lifetime is erased. Workers use `f` and `next` only between taking the job (under the
            let f: &'static (dyn Fn(usize) + Sync) = unsafe { core::mem::transmute(f) };
            let need_wake = {
                let mut st = self.lock();
                st.job = Some(Job { f, next: &next, n });
                self.sh.posted.store(self.sh.t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
                st.epoch += 1;
                st.panicked = false;
                self.sh.panicked.store(false, Ordering::Relaxed);
                self.sh.epoch.store(st.epoch, Ordering::Release);
                self.sh.sleeping.load(Ordering::Acquire) > 0
            };
            if need_wake {
                self.sh.wake.notify_all();
            }
            struct Finish<'a>(&'a Pool);
            impl Drop for Finish<'_> {
                fn drop(&mut self) {
                    let mut st = self.0.lock();
                    st.job = None;
                    if st.active > 0 {
                        drop(st);
                        let sh = &self.0.sh;
                        spin_for(sh.wake_ns.load(Ordering::Relaxed), sh.timed.load(Ordering::Relaxed), || sh.active.load(Ordering::Acquire) == 0);
                        st = self.0.lock();
                    }
                    if st.active > 0 {
                        self.0.sh.done_waiting.store(true, Ordering::Release);
                        while st.active > 0 {
                            st = self.0.sh.done.wait(st).unwrap_or_else(|e| e.into_inner());
                        }
                        self.0.sh.done_waiting.store(false, Ordering::Release);
                    }
                }
            }
            let fin = Finish(self);
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= n {
                    break;
                }
                f(i);
            }
            drop(fin);
            if self.sh.panicked.load(Ordering::Acquire) {
                panic!("tinyasr: a parallel task panicked");
            }
        }

        fn start(&self) {
            let mut w = self.workers.lock().unwrap_or_else(|e| e.into_inner());
            if w.is_empty() && self.threads > 1 {
                self.sh.timed.store(timed_spin(), Ordering::Relaxed);
            }
            while w.len() + 1 < self.threads {
                let sh = self.sh.clone();
                match std::thread::Builder::new().name("tinyasr".into()).spawn(move || worker(&sh)) {
                    Ok(h) => w.push(h),
                    Err(_) => break,
                }
            }
            self.started.store(true, Ordering::Release);
        }
    }

    #[allow(unsafe_code)]
    fn worker(sh: &Shared) {
        let mut seen = 0;
        loop {
            spin_for(sh.wake_ns.load(Ordering::Relaxed), sh.timed.load(Ordering::Relaxed), || sh.epoch.load(Ordering::Acquire) != seen);
            let job = {
                let mut st = sh.st.lock().unwrap_or_else(|e| e.into_inner());
                let mut slept = false;
                loop {
                    if st.quit {
                        return;
                    }
                    if let Some(j) = st.job.filter(|_| st.epoch != seen) {
                        seen = st.epoch;
                        st.active += 1;
                        sh.active.store(st.active, Ordering::Release);
                        if slept {
                            let ns = (sh.t0.elapsed().as_nanos() as u64).saturating_sub(sh.posted.load(Ordering::Relaxed)).min(1_000_000);
                            let old = sh.wake_ns.load(Ordering::Relaxed);
                            sh.wake_ns.store((7 * old + ns) / 8, Ordering::Relaxed);
                        }
                        break j;
                    }
                    sh.sleeping.fetch_add(1, Ordering::Release);
                    st = sh.wake.wait(st).unwrap_or_else(|e| e.into_inner());
                    sh.sleeping.fetch_sub(1, Ordering::Release);
                    slept = true;
                }
            };
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // SAFETY: the job is valid until this worker reports back below (`Pool::run`).
                let (f, next) = unsafe { (&*job.f, &*job.next) };
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= job.n {
                        break;
                    }
                    f(i);
                }
            }));
            if r.is_err() {
                sh.panicked.store(true, Ordering::Release);
            }
            let mut st = sh.st.lock().unwrap_or_else(|e| e.into_inner());
            st.panicked |= r.is_err();
            st.active -= 1;
            sh.active.store(st.active, Ordering::Release);
            if st.active == 0 && sh.done_waiting.load(Ordering::Acquire) {
                sh.done.notify_all();
            }
        }
    }

    impl Drop for Pool {
        fn drop(&mut self) {
            self.lock().quit = true;
            self.sh.wake.notify_all();
            for h in self.workers.get_mut().unwrap_or_else(|e| e.into_inner()).drain(..) {
                let _ = h.join();
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn cpu_lists() {
            assert_eq!(cpu_list("0-5,7\n"), Some(vec![0, 1, 2, 3, 4, 5, 7]));
            assert_eq!(cpu_list("6 7\n"), Some(vec![6, 7]));
            assert_eq!(cpu_list("6,7"), Some(vec![6, 7]));
            assert_eq!(cpu_list(""), Some(vec![]));
            assert_eq!(cpu_list("3-1"), None);
            assert_eq!(cpu_list("x"), None);
            let _ = timed_spin();
        }

        #[test]
        fn pool_runs_every_task_once() {
            let ex = Arc::new(Exec::Pool(Pool::new(3)));
            enter(Some(&ex), || {
                for n in [0usize, 1, 2, 7, 1000] {
                    let mut v = vec![0u32; n * 3];
                    chunks_mut(&mut v, 3, usize::MAX, |i, c| c.iter_mut().for_each(|x| *x += i as u32 + 1));
                    assert!(v.chunks(3).enumerate().all(|(i, c)| c.iter().all(|&x| x == i as u32 + 1)));
                    assert_eq!(map(n, usize::MAX, |i| i * i), (0..n).map(|i| i * i).collect::<Vec<_>>());
                }
                let r = map(4, usize::MAX, |i| map(3, usize::MAX, |j| i * 10 + j));
                assert_eq!(r[3], vec![30, 31, 32]);
            });
        }

        #[test]
        fn host_parallel_for() {
            let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let c = calls.clone();
            let host: ParallelFor = Box::new(move |n, f| {
                c.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                std::thread::scope(|s| {
                    for i in 0..n {
                        s.spawn(move || f(i));
                    }
                });
            });
            let ex = Arc::new(Exec::Host(host, 4));
            let v = enter(Some(&ex), || map(5, usize::MAX, |i| i + 1));
            assert_eq!(v, vec![1, 2, 3, 4, 5]);
            assert_eq!(calls.load(std::sync::atomic::Ordering::Relaxed), 1);
        }

        #[test]
        fn task_panic_reaches_the_caller() {
            let ex = Arc::new(Exec::Pool(Pool::new(2)));
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| enter(Some(&ex), || map(64, usize::MAX, |i| if i == 63 { panic!("boom") } else { i }))));
            assert!(r.is_err());
            assert_eq!(enter(Some(&ex), || map(3, usize::MAX, |i| i)), vec![0, 1, 2]);
        }
    }
}

#[cfg(not(feature = "std"))]
mod imp {
    use alloc::vec::Vec;

    pub fn threads() -> usize {
        1
    }

    pub fn serial<R>(body: impl FnOnce() -> R) -> R {
        body()
    }

    pub fn chunks_mut<T>(out: &mut [T], len: usize, _work: usize, f: impl Fn(usize, &mut [T])) {
        out.chunks_mut(len.max(1)).enumerate().for_each(|(i, c)| f(i, c));
    }

    pub fn map<T>(n: usize, _work: usize, f: impl Fn(usize) -> T) -> Vec<T> {
        (0..n).map(f).collect()
    }
}

#[cfg(not(feature = "std"))]
pub use imp::*;
