use crate::application::{part_name, AppChange};
use nessa_cloud_contract::{ChangePart, Person};
use rquickjs::allocator::{Allocator, RustAllocator};
use rquickjs::{
    Array, Context, Ctx, Error, Exception, Function, Object, Runtime, TypedArray, Value,
};
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::process;
use std::thread;

pub const MOVING_COMMAND: &str = "move-app-content";

const SCRIPT: &str = include_str!("../../app-script/moved-copy.js");
const HOST: &str = "\
globalThis.TextEncoder = class { encode(text) { return hostEncode(text) } };
globalThis.TextDecoder = class { decode(bytes) { return hostDecode(bytes) } };
globalThis.crypto = { getRandomValues: (bytes) => bytes };
globalThis.console = { log() {}, warn() {}, error() {} };";
const STACK_BYTES: usize = 12 << 20;
const THREAD_BYTES: usize = 16 << 20;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ending {
    Moved = 0,
    SavedCopyUnreadable = 3,
    TooMuchMemory = 4,
    Failed = 5,
    NobodyWaits = 6,
}

impl Ending {
    fn of(told: u8) -> Self {
        let known = [Self::Moved, Self::SavedCopyUnreadable, Self::TooMuchMemory];
        let found = known.into_iter().find(|one| told == *one as u8);
        found.unwrap_or(Self::Failed)
    }

    fn tell(self) -> io::Result<()> {
        let mut out = io::stdout().lock();
        out.write_all(&[self as u8])?;
        out.flush()
    }

    fn stop(self) -> ! {
        let _nobody_reads = self.tell();
        process::exit(self as i32)
    }
}

pub(super) fn read_answer(from: &mut impl Read, most: usize) -> io::Result<(Ending, Vec<u8>)> {
    let mut told = [0];
    from.read_exact(&mut told)?;
    let ending = Ending::of(told[0]);
    if ending != Ending::Moved {
        return Ok((ending, Vec::new()));
    }
    let length = read_length(from)?;
    if length > most {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    Ok((ending, read_exactly(from, length)?))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Actor<'a> {
    who: &'a Person,
    agent: Option<&'a str>,
    at_ms: u64,
}

pub(super) struct Given {
    pub(super) memory_bytes: usize,
    pub(super) saved: Option<Vec<u8>>,
    pub(super) changes: Vec<AppChange>,
    pub(super) keeps_comments: bool,
}

#[derive(Serialize, Deserialize)]
struct ChangeHead {
    part: ChangePart,
    by: Person,
    agent: Option<String>,
    at_ms: u64,
    length: usize,
}

#[derive(Serialize, Deserialize)]
struct Head {
    memory_bytes: usize,
    saved: Option<usize>,
    changes: Vec<ChangeHead>,
    keeps_comments: bool,
}

fn read_length(from: &mut impl Read) -> io::Result<usize> {
    let mut length = [0; 8];
    from.read_exact(&mut length)?;
    usize::try_from(u64::from_be_bytes(length)).map_err(io::Error::other)
}

fn read_exactly(from: &mut impl Read, length: usize) -> io::Result<Vec<u8>> {
    let mut bytes = vec![0; length];
    from.read_exact(&mut bytes)?;
    Ok(bytes)
}

impl Given {
    pub(super) fn write(&self, to: &mut impl Write) -> io::Result<()> {
        let changes = self.changes.iter().map(|one| ChangeHead {
            part: one.part,
            by: one.by.clone(),
            agent: one.agent.clone(),
            at_ms: one.at_ms,
            length: one.plain.len(),
        });
        let head = Head {
            memory_bytes: self.memory_bytes,
            saved: self.saved.as_ref().map(|saved| saved.len()),
            changes: changes.collect(),
            keeps_comments: self.keeps_comments,
        };
        let head = serde_json::to_vec(&head)?;
        to.write_all(&(head.len() as u64).to_be_bytes())?;
        to.write_all(&head)?;
        if let Some(saved) = &self.saved {
            to.write_all(saved)?;
        }
        for change in &self.changes {
            to.write_all(&change.plain)?;
        }
        to.flush()
    }

    fn read(from: &mut impl Read) -> io::Result<Self> {
        let length = read_length(from)?;
        let head = read_exactly(from, length)?;
        let head: Head = serde_json::from_slice(&head)?;
        let saved = head.saved.map(|length| read_exactly(from, length));
        let saved = saved.transpose()?;
        let changes = head.changes.into_iter().map(|one| {
            Ok(AppChange {
                part: one.part,
                by: one.by,
                agent: one.agent,
                at_ms: one.at_ms,
                plain: read_exactly(from, one.length)?,
            })
        });
        Ok(Self {
            memory_bytes: head.memory_bytes,
            saved,
            changes: changes.collect::<io::Result<_>>()?,
            keeps_comments: head.keeps_comments,
        })
    }
}

fn copied(bytes: &TypedArray<'_, u8>) -> Vec<u8> {
    unsafe { bytes.as_bytes() }
        .map(<[u8]>::to_vec)
        .unwrap_or_default()
}

fn encoded<'js>(ctx: Ctx<'js>, text: String) -> rquickjs::Result<TypedArray<'js, u8>> {
    TypedArray::new(ctx, text.into_bytes())
}

fn decoded(ctx: Ctx<'_>, bytes: TypedArray<'_, u8>) -> rquickjs::Result<String> {
    String::from_utf8(copied(&bytes)).map_err(|_| Exception::throw_type(&ctx, "not UTF-8"))
}

struct EndsOverLimit {
    used: usize,
    limit: usize,
}

impl EndsOverLimit {
    fn asked(&self, more: usize) {
        if self.used.saturating_add(more) > self.limit {
            Ending::TooMuchMemory.stop();
        }
    }

    fn given(&mut self, before: usize, memory: *mut u8) -> *mut u8 {
        if memory.is_null() {
            Ending::TooMuchMemory.stop();
        }
        self.used = self
            .used
            .saturating_sub(before)
            .saturating_add(unsafe { RustAllocator::usable_size(memory) });
        memory
    }
}

unsafe impl Allocator for EndsOverLimit {
    fn alloc(&mut self, size: usize) -> *mut u8 {
        self.asked(size);
        let memory = RustAllocator.alloc(size);
        self.given(0, memory)
    }

    fn calloc(&mut self, count: usize, size: usize) -> *mut u8 {
        if count == 0 || size == 0 {
            return std::ptr::null_mut();
        }
        let Some(total) = count.checked_mul(size) else {
            Ending::TooMuchMemory.stop();
        };
        self.asked(total);
        let memory = RustAllocator.calloc(count, size);
        self.given(0, memory)
    }

    unsafe fn dealloc(&mut self, memory: *mut u8) {
        if memory.is_null() {
            return;
        }
        self.used = self.used.saturating_sub(RustAllocator::usable_size(memory));
        RustAllocator.dealloc(memory);
    }

    unsafe fn realloc(&mut self, memory: *mut u8, size: usize) -> *mut u8 {
        if size == 0 {
            self.dealloc(memory);
            return std::ptr::null_mut();
        }
        if memory.is_null() {
            return self.alloc(size);
        }
        let before = RustAllocator::usable_size(memory);
        self.asked(size.saturating_sub(before));
        let memory = RustAllocator.realloc(memory, size);
        self.given(before, memory)
    }

    unsafe fn usable_size(memory: *mut u8) -> usize {
        if memory.is_null() {
            0
        } else {
            RustAllocator::usable_size(memory)
        }
    }
}

fn ran<'js>(ctx: &Ctx<'js>, given: &Given) -> rquickjs::Result<Option<Vec<u8>>> {
    let globals = ctx.globals();
    globals.set("hostEncode", Function::new(ctx.clone(), encoded)?)?;
    globals.set("hostDecode", Function::new(ctx.clone(), decoded)?)?;
    ctx.eval::<(), _>(HOST)?;
    ctx.eval::<(), _>(SCRIPT)?;
    let bytes = |plain: &[u8]| TypedArray::<u8>::new_copy(ctx.clone(), plain);
    let changes = Array::new(ctx.clone())?;
    for (at, one) in given.changes.iter().enumerate() {
        let actor = Actor {
            who: &one.by,
            agent: one.agent.as_deref(),
            at_ms: one.at_ms,
        };
        let actor = serde_json::to_string(&actor).map_err(|_| Error::Unknown)?;
        let change = Object::new(ctx.clone())?;
        change.set("part", part_name(one.part))?;
        change.set("plain", bytes(&one.plain)?)?;
        change.set("by", ctx.json_parse(actor)?)?;
        changes.set(at, change)?;
    }
    let saved = match &given.saved {
        Some(saved) => bytes(saved)?.into_value(),
        None => Value::new_null(ctx.clone()),
    };
    let moved_copy: Function<'js> = globals.get("movedCopy")?;
    let moved: Option<TypedArray<'js, u8>> =
        moved_copy.call((saved, changes, given.keeps_comments))?;
    Ok(moved.map(|moved| copied(&moved)))
}

fn moved(given: &Given) -> rquickjs::Result<Option<Vec<u8>>> {
    let changes = given.changes.iter().map(|change| change.plain.len());
    let saved = given.saved.as_ref().map_or(0, |saved| saved.len());
    let runtime = Runtime::new_with_alloc(EndsOverLimit {
        used: saved + changes.sum::<usize>(),
        limit: given.memory_bytes,
    })?;
    runtime.set_max_stack_size(STACK_BYTES);
    Context::full(&runtime)?.with(|ctx| ran(&ctx, given))
}

fn end_when_nobody_waits() {
    let _ = io::stdin().lock().read(&mut [0]);
    process::exit(Ending::NobodyWaits as i32);
}

fn answered() -> io::Result<()> {
    let given = Given::read(&mut io::stdin().lock())?;
    thread::spawn(end_when_nobody_waits);
    let answer = match moved(&given) {
        Ok(Some(answer)) => answer,
        Ok(None) => return Ending::SavedCopyUnreadable.tell(),
        Err(_) => return Ending::Failed.tell(),
    };
    Ending::Moved.tell()?;
    let mut out = io::stdout().lock();
    out.write_all(&(answer.len() as u64).to_be_bytes())?;
    out.write_all(&answer)?;
    out.flush()
}

pub fn move_app_content() -> process::ExitCode {
    let thread = thread::Builder::new().stack_size(THREAD_BYTES);
    let answered = thread.spawn(answered).map(thread::JoinHandle::join);
    match answered {
        Ok(Ok(Ok(()))) => process::ExitCode::SUCCESS,
        _ => process::ExitCode::FAILURE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ends_over_limit_handles_null_pointers_and_zero_size_realloc() {
        let mut allocator = EndsOverLimit {
            used: 0,
            limit: 64 * 1024,
        };
        unsafe {
            assert_eq!(EndsOverLimit::usable_size(std::ptr::null_mut()), 0);
            allocator.dealloc(std::ptr::null_mut());
            assert_eq!(allocator.used, 0);

            let ptr = allocator.realloc(std::ptr::null_mut(), 64);
            assert!(!ptr.is_null());
            assert!(allocator.used >= 64);

            let grown = allocator.realloc(ptr, 256);
            assert!(!grown.is_null());
            assert!(allocator.used >= 256);

            let freed = allocator.realloc(grown, 0);
            assert!(freed.is_null());
            assert_eq!(allocator.used, 0);

            let noop = allocator.realloc(std::ptr::null_mut(), 0);
            assert!(noop.is_null());
            assert_eq!(allocator.used, 0);
        }
    }

    #[test]
    fn ends_over_limit_calloc_returns_null_for_zero_and_tracks_nonzero() {
        let mut allocator = EndsOverLimit {
            used: 0,
            limit: 64 * 1024,
        };
        assert!(allocator.calloc(0, 32).is_null());
        assert!(allocator.calloc(32, 0).is_null());
        assert!(allocator.calloc(0, 0).is_null());
        assert_eq!(allocator.used, 0);

        let ptr = allocator.calloc(4, 16);
        assert!(!ptr.is_null());
        assert!(allocator.used >= 64);
        unsafe {
            allocator.dealloc(ptr);
        }
        assert_eq!(allocator.used, 0);
    }
}
