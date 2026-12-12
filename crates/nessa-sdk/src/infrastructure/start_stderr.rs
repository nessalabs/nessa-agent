use crate::infrastructure::clock::{within, Clock, ClockInstant};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::watch;
use tokio::task::JoinHandle;

pub(crate) const TAIL_BYTES: usize = 2048;
const MASKED_MIN_BYTES: usize = 8;
const READ_BYTES: usize = 1024;

pub(crate) struct StartStderr {
    tail: Arc<Mutex<Tail>>,
    ended: watch::Receiver<bool>,
    masks: Vec<(String, String)>,
    drain: JoinHandle<()>,
}

struct Tail {
    keep: bool,
    bytes: VecDeque<u8>,
    capacity: usize,
    cut: bool,
}

impl StartStderr {
    pub(crate) fn read<R>(stderr: R, environment: Vec<(String, String)>) -> Self
    where
        R: AsyncRead + Unpin + Send + 'static,
    {
        let mut masks: Vec<(String, String)> = environment
            .into_iter()
            .filter(|(_, value)| value.len() >= MASKED_MIN_BYTES)
            .collect();
        masks.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
        let tail = Arc::new(Mutex::new(Tail {
            keep: true,
            bytes: VecDeque::new(),
            capacity: TAIL_BYTES + reserve(&masks),
            cut: false,
        }));
        let (ended_tx, ended) = watch::channel(false);
        let drain = tokio::spawn(drain(stderr, Arc::clone(&tail), ended_tx));
        Self {
            tail,
            ended,
            masks,
            drain,
        }
    }

    pub(crate) fn stop_keeping(&self) {
        let mut tail = self.tail.lock().unwrap_or_else(PoisonError::into_inner);
        tail.keep = false;
        tail.bytes = VecDeque::new();
        tail.cut = false;
    }

    pub(crate) async fn tail_by(&mut self, clock: &dyn Clock, deadline: ClockInstant) -> String {
        let _ = within(clock, deadline, self.ended.wait_for(|ended| *ended)).await;
        let (bytes, cut): (Vec<u8>, bool) = {
            let tail = self.tail.lock().unwrap_or_else(PoisonError::into_inner);
            (tail.bytes.iter().copied().collect(), tail.cut)
        };
        let shown = shown(&bytes, &self.masks, cut);
        let text = String::from_utf8_lossy(&shown).into_owned();
        let start = boundary_from(&text, text.len().saturating_sub(TAIL_BYTES));
        text[start..].to_owned()
    }
}

fn shown(raw: &[u8], masks: &[(String, String)], cut: bool) -> Vec<u8> {
    let start = if cut && !masks.is_empty() {
        let reserve = reserve(masks).min(raw.len());
        raw[reserve..]
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(reserve, |newline| reserve + newline + 1)
    } else {
        0
    };
    let end = masks
        .iter()
        .filter_map(|(_, value)| {
            let value = value.as_bytes();
            (1..value.len())
                .rev()
                .find(|length| raw.ends_with(&value[..*length]))
                .map(|length| raw.len() - length)
        })
        .min()
        .unwrap_or(raw.len())
        .max(start);
    let mut covered: Vec<(usize, usize, &str)> = masks
        .iter()
        .flat_map(|(name, value)| {
            let value = value.as_bytes();
            raw.windows(value.len())
                .enumerate()
                .filter(move |(_, window)| *window == value)
                .map(move |(at, _)| (at, at + value.len(), name.as_str()))
        })
        .collect();
    covered.sort_unstable();
    let mut out = Vec::with_capacity(end - start);
    let mut at = start;
    let mut ranges = covered.iter().peekable();
    while at < end {
        while ranges.next_if(|(_, until, _)| *until <= at).is_some() {}
        match ranges.peek() {
            Some((from, _, _)) if *from <= at => {
                let mut until = at;
                let mut names: Vec<&str> = Vec::new();
                while let Some((_, reaches, name)) =
                    ranges.next_if(|(from, _, _)| *from <= until.max(at))
                {
                    until = until.max(*reaches);
                    if !names.contains(name) {
                        names.push(name);
                    }
                }
                for name in names {
                    out.push(b'$');
                    out.extend_from_slice(name.as_bytes());
                }
                at = until;
            }
            _ => {
                out.push(raw[at]);
                at += 1;
            }
        }
    }
    out
}

fn boundary_from(text: &str, at: usize) -> usize {
    (at.min(text.len())..=text.len())
        .find(|index| text.is_char_boundary(*index))
        .unwrap_or(text.len())
}

impl Drop for StartStderr {
    fn drop(&mut self) {
        self.drain.abort();
    }
}

fn reserve(masks: &[(String, String)]) -> usize {
    masks.first().map_or(0, |(_, value)| value.len())
}

async fn drain<R>(mut stderr: R, tail: Arc<Mutex<Tail>>, ended: watch::Sender<bool>)
where
    R: AsyncRead + Unpin,
{
    let mut chunk = [0u8; READ_BYTES];
    loop {
        let read = match stderr.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            Ok(read) => read,
        };
        let mut tail = tail.lock().unwrap_or_else(PoisonError::into_inner);
        if tail.keep {
            tail.bytes.extend(&chunk[..read]);
            let over = tail.bytes.len().saturating_sub(tail.capacity);
            if over > 0 {
                tail.bytes.drain(..over);
                tail.cut = true;
            }
        }
    }
    let _ = ended.send(true);
}

#[cfg(test)]
#[path = "../../tests/infrastructure/start_stderr.rs"]
mod tests;
