use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};

use tokio::sync::{mpsc, Notify};

use super::TerminalSignal;

pub fn view_queue(room: usize) -> (ViewSender, ViewReceiver) {
    let (queue, output) = mpsc::channel(room);
    let endings = Arc::new(Endings::default());
    let sender = ViewSender {
        queue,
        endings: Arc::clone(&endings),
    };
    (sender, ViewReceiver { output, endings })
}

#[derive(Clone)]
pub struct ViewSender {
    queue: mpsc::Sender<TerminalSignal>,
    endings: Arc<Endings>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct NoRoom;

impl ViewSender {
    pub fn try_send(&self, signal: TerminalSignal) -> Result<(), NoRoom> {
        self.queue.try_send(signal).map_err(|_| NoRoom)
    }

    pub(super) fn end(&self, signals: Vec<TerminalSignal>) {
        let mut signals = signals.into_iter();
        while let Some(signal) = signals.next() {
            match self.queue.try_send(signal) {
                Ok(()) => {}
                Err(mpsc::error::TrySendError::Closed(_)) => return,
                Err(mpsc::error::TrySendError::Full(signal)) => {
                    let mut held = self.endings.held();
                    held.push_back(signal);
                    held.extend(signals);
                    drop(held);
                    self.endings.added.notify_one();
                    return;
                }
            }
        }
    }

    pub(super) fn shows_again(&self, terminal: &str, view: &str) -> Vec<TerminalSignal> {
        let mut held = self.endings.held();
        let (its_own, others): (VecDeque<_>, VecDeque<_>) =
            held.drain(..).partition(|signal| match signal {
                TerminalSignal::Output {
                    terminal_id,
                    view_id,
                    ..
                } => terminal_id == terminal && view_id == view,
                TerminalSignal::Listed => false,
            });
        *held = others;
        Vec::from(its_own)
    }

    #[cfg(unix)]
    pub(super) fn same_channel(&self, other: &Self) -> bool {
        self.queue.same_channel(&other.queue)
    }
}

pub struct ViewReceiver {
    output: mpsc::Receiver<TerminalSignal>,
    endings: Arc<Endings>,
}

impl ViewReceiver {
    pub async fn recv(&mut self) -> Option<TerminalSignal> {
        loop {
            tokio::select! {
                biased;
                signal = self.output.recv() => return signal,
                () = self.endings.added.notified() => {
                    if let Some(signal) = self.endings.next() {
                        return Some(signal);
                    }
                }
            }
        }
    }

    pub fn try_recv(&mut self) -> Option<TerminalSignal> {
        self.output.try_recv().ok().or_else(|| self.endings.next())
    }
}

#[derive(Default)]
struct Endings {
    held: Mutex<VecDeque<TerminalSignal>>,
    added: Notify,
}

impl Endings {
    fn held(&self) -> MutexGuard<'_, VecDeque<TerminalSignal>> {
        self.held
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn next(&self) -> Option<TerminalSignal> {
        let mut held = self.held();
        let signal = held.pop_front();
        if !held.is_empty() {
            self.added.notify_one();
        }
        signal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(view: &str, message: &str) -> TerminalSignal {
        TerminalSignal::Output {
            terminal_id: "t".into(),
            view_id: view.into(),
            message: message.into(),
        }
    }

    #[tokio::test]
    async fn spec_connwork_003_an_ending_waits_behind_a_full_queue() {
        let (sender, mut receiver) = view_queue(2);
        sender.try_send(said("a", "one")).unwrap();
        sender.end(vec![said("a", "error"), said("a", "exit")]);
        sender.end(vec![said("b", "error"), said("b", "exit")]);
        assert_eq!(sender.try_send(said("a", "late")), Err(NoRoom));
        for (view, message) in [
            ("a", "one"),
            ("a", "error"),
            ("a", "exit"),
            ("b", "error"),
            ("b", "exit"),
        ] {
            assert_eq!(receiver.recv().await, Some(said(view, message)));
        }
        assert_eq!(receiver.try_recv(), None);
        drop(sender);
        assert_eq!(receiver.recv().await, None);
    }

    #[tokio::test]
    async fn spec_connwork_003_an_ending_wakes_a_window_that_waits() {
        let (sender, mut receiver) = view_queue(1);
        let waits = tokio::spawn(async move {
            let first = receiver.recv().await;
            (first, receiver.recv().await)
        });
        tokio::task::yield_now().await;
        sender.end(vec![said("a", "error"), said("a", "exit")]);
        let (first, second) = waits.await.unwrap();
        assert_eq!(first, Some(said("a", "error")));
        assert_eq!(second, Some(said("a", "exit")));
    }

    #[test]
    fn a_view_shown_again_does_not_hear_its_old_ending() {
        let (sender, mut receiver) = view_queue(1);
        sender.try_send(said("a", "one")).unwrap();
        sender.end(vec![said("a", "exit")]);
        sender.end(vec![said("b", "exit")]);
        let unheard = sender.shows_again("t", "a");
        assert_eq!(unheard, [said("a", "exit")]);
        assert_eq!(receiver.try_recv(), Some(said("a", "one")));
        assert_eq!(receiver.try_recv(), Some(said("b", "exit")));
        assert_eq!(receiver.try_recv(), None);
    }

    #[test]
    fn a_window_that_has_gone_keeps_no_ending() {
        let (sender, receiver) = view_queue(1);
        drop(receiver);
        sender.end(vec![said("a", "exit")]);
        assert!(sender.endings.held().is_empty());
    }
}
