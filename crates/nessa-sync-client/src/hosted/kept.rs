//! One [`TokenStore`] for every place a client keeps its sign-ins: a private
//! file per origin on a computer, the Keychain on a phone. The place only
//! reads and writes bytes and lets one holder at a time take a turn; what
//! the bytes mean, and how the generation moves, is decided here once.
use super::{HeldTokens, HostedError, HostedTokens, TokenStore};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use zeroize::Zeroizing;

/// Something held for the length of one turn: dropping it ends the turn.
pub trait Turn {}
impl<T> Turn for T {}

/// The origins whose turn someone in this process holds. One set for the
/// whole process, so every store over the same place waits on the same
/// turn however many were built.
static HELD: Mutex<Option<HashSet<String>>> = Mutex::new(None);
static RELEASED: Condvar = Condvar::new();

/// `origin`'s turn in this process: waits until no other holder in this
/// process has it. A place kept by one process (a phone's Keychain) needs
/// nothing more; a place several processes share adds its own lock.
///
/// # Errors
/// [`HostedError::Store`] when a holder panicked while holding the set.
pub fn process_turn(origin: &str) -> Result<Box<dyn Turn>, HostedError> {
    let mut held = HELD.lock().map_err(|_| HostedError::Store)?;
    while held.get_or_insert_with(HashSet::new).contains(origin) {
        held = RELEASED.wait(held).map_err(|_| HostedError::Store)?;
    }
    held.get_or_insert_with(HashSet::new)
        .insert(origin.to_owned());
    Ok(Box::new(ProcessTurn(origin.to_owned())))
}

struct ProcessTurn(String);
impl Drop for ProcessTurn {
    fn drop(&mut self) {
        let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(set) = held.as_mut() {
            set.remove(&self.0);
        }
        drop(held);
        RELEASED.notify_all();
    }
}

/// Where one origin's sign-in is kept as bytes.
pub trait TokenSlots: Send + Sync {
    /// Wait until no other holder (in this or another process) has
    /// `origin`'s slot, then keep it until the answer is dropped.
    ///
    /// # Errors
    /// [`HostedError::Store`] when the turn cannot be taken.
    fn turn<'a>(&'a self, origin: &str) -> Result<Box<dyn Turn + 'a>, HostedError>;
    /// The bytes last written for `origin`, if any.
    ///
    /// # Errors
    /// [`HostedError::Store`] when they cannot be read.
    fn read(&self, origin: &str) -> Result<Option<Zeroizing<Vec<u8>>>, HostedError>;
    /// Replace `origin`'s bytes, all at once.
    ///
    /// # Errors
    /// [`HostedError::Store`] when they cannot be written.
    fn write(&self, origin: &str, bytes: &[u8]) -> Result<(), HostedError>;
}

/// The [`TokenStore`] over a place's [`TokenSlots`].
#[derive(Clone)]
pub struct SlotTokenStore(Arc<dyn TokenSlots>);

impl SlotTokenStore {
    /// Keep sign-ins in `slots`.
    pub fn new(slots: Arc<dyn TokenSlots>) -> Self {
        Self(slots)
    }
}

/// What a slot holds. The origin is written into it, so bytes read under
/// another origin's name are refused.
#[derive(Serialize, Deserialize)]
struct Kept {
    origin: String,
    tokens: Option<HostedTokens>,
    generation: u64,
}

/// Slot bytes larger than this are not a sign-in.
const KEPT_LIMIT: usize = 64 * 1024;

impl TokenStore for SlotTokenStore {
    fn hold<'a>(&'a self, origin: &'a str) -> Result<Box<dyn HeldTokens + 'a>, HostedError> {
        let turn = self.0.turn(origin)?;
        let (tokens, generation) = match self.0.read(origin)? {
            None => (None, 0),
            Some(bytes) if bytes.len() > KEPT_LIMIT => return Err(HostedError::Store),
            Some(bytes) => {
                let kept: Kept = serde_json::from_slice(&bytes).map_err(|_| HostedError::Store)?;
                if kept.origin != origin {
                    return Err(HostedError::Store);
                }
                (kept.tokens, kept.generation)
            }
        };
        Ok(Box::new(HeldSlot {
            slots: self.0.as_ref(),
            origin,
            tokens,
            generation,
            _turn: turn,
        }))
    }
}

struct HeldSlot<'a> {
    slots: &'a dyn TokenSlots,
    origin: &'a str,
    tokens: Option<HostedTokens>,
    generation: u64,
    _turn: Box<dyn Turn + 'a>,
}

impl HeldSlot<'_> {
    fn write(&self, tokens: Option<&HostedTokens>, generation: u64) -> Result<(), HostedError> {
        let bytes = Zeroizing::new(
            serde_json::to_vec(&Kept {
                origin: self.origin.to_owned(),
                tokens: tokens.cloned(),
                generation,
            })
            .map_err(|_| HostedError::Store)?,
        );
        self.slots.write(self.origin, &bytes)
    }
}

impl HeldTokens for HeldSlot<'_> {
    fn tokens(&self) -> Option<&HostedTokens> {
        self.tokens.as_ref()
    }
    fn generation(&self) -> u64 {
        self.generation
    }
    fn replace(&mut self, next: Option<HostedTokens>) -> Result<(), HostedError> {
        self.write(next.as_ref(), self.generation)?;
        self.tokens = next;
        Ok(())
    }
    fn renew(&mut self, next: Option<HostedTokens>) -> Result<(), HostedError> {
        let generation = self.generation.checked_add(1).ok_or(HostedError::Store)?;
        self.write(next.as_ref(), generation)?;
        self.tokens = next;
        self.generation = generation;
        Ok(())
    }
}
