use super::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::watch;

impl TerminalHub {
    pub fn connect(
        &self,
        owner: TerminalOwner,
        connection: u64,
    ) -> (TerminalLink, TerminalSignals) {
        let by = owner.clone();
        self.link(owner, by, connection)
    }

    pub fn connect_as(
        &self,
        owner: TerminalOwner,
        by: TerminalOwner,
    ) -> (TerminalLink, TerminalSignals) {
        let connection = self.own_links.fetch_add(1, Ordering::Relaxed);
        self.link(owner, by, connection)
    }

    fn link(
        &self,
        owner: TerminalOwner,
        by: TerminalOwner,
        connection: u64,
    ) -> (TerminalLink, TerminalSignals) {
        let (out, output) = super::super::view_queue(CONNECTION_QUEUE);
        let (listed, list_changes) = watch::channel(0);
        let link = TerminalLink {
            hub: self.me.clone(),
            connection,
            owner,
            by,
            out,
            listed: Arc::new(listed),
            listening: AtomicBool::new(false),
        };
        (
            link,
            TerminalSignals {
                output,
                listed: Some(list_changes),
            },
        )
    }

    fn attach(
        &self,
        link: &TerminalLink,
        id: &str,
        view: &str,
        fit: GridSize,
    ) -> Result<(), TerminalError> {
        self.with_terminal_tx(id, || self.attach_in(link, id, view, fit))
    }

    fn attach_in(
        &self,
        link: &TerminalLink,
        id: &str,
        view: &str,
        fit: GridSize,
    ) -> Result<(), TerminalError> {
        let key = link.key(view);
        self.with_terminal(&link.owner, id, |live| {
            Self::show(live, link, id, view, fit)?;
            if live.size_owner.is_none() {
                Self::take_size(live, key, fit)?;
            }
            Ok(())
        })
    }

    fn show(
        live: &mut Live,
        link: &TerminalLink,
        id: &str,
        view: &str,
        fit: GridSize,
    ) -> Result<(), TerminalError> {
        let key = link.key(view);
        if !live.views.contains_key(&key) && live.views.len() >= MAX_VIEWS_PER_TERMINAL {
            return Err(TerminalError::Limit);
        }
        let unheard = link.out.shows_again(id, view);
        let attached = live.running.send(EngineCommand::Attach {
            key: key.clone(),
            out: link.out.clone(),
        });
        if let Err(refused) = attached {
            link.out.end(unheard);
            return Err(refused);
        }
        live.views.insert(key, fit);
        Ok(())
    }

    fn look(&self, link: &TerminalLink, id: &str, view: &str) -> Result<(), TerminalError> {
        self.with_terminal_tx(id, || {
            self.with_terminal(&link.owner, id, |live| {
                let size = live.size;
                Self::show(live, link, id, view, size)
            })
        })
    }

    fn focus(
        &self,
        link: &TerminalLink,
        id: &str,
        view: &str,
        fit: GridSize,
    ) -> Result<(), TerminalError> {
        self.with_terminal_tx(id, || self.focus_in(link, id, view, fit))
    }

    fn focus_in(
        &self,
        link: &TerminalLink,
        id: &str,
        view: &str,
        fit: GridSize,
    ) -> Result<(), TerminalError> {
        let key = link.key(view);
        self.with_terminal(&link.owner, id, |live| {
            if !live.views.contains_key(&key) {
                return Err(TerminalError::NotFound);
            }
            live.views.insert(key.clone(), fit);
            Self::take_size(live, key, fit)?;
            Ok(())
        })
    }

    fn take_size(live: &mut Live, key: ViewKey, fit: GridSize) -> Result<(), TerminalError> {
        if live.size != fit {
            live.running.send(EngineCommand::Resize(fit))?;
            live.size = fit;
        }
        live.size_owner = Some(key);
        Ok(())
    }

    fn fit(
        &self,
        link: &TerminalLink,
        id: &str,
        view: &str,
        fit: GridSize,
    ) -> Result<(), TerminalError> {
        self.with_terminal_tx(id, || self.fit_in(link, id, view, fit))
    }

    fn fit_in(
        &self,
        link: &TerminalLink,
        id: &str,
        view: &str,
        fit: GridSize,
    ) -> Result<(), TerminalError> {
        let key = link.key(view);
        self.with_terminal(&link.owner, id, |live| {
            if !live.views.contains_key(&key) {
                return Err(TerminalError::NotFound);
            }
            live.views.insert(key.clone(), fit);
            match &live.size_owner {
                Some(owner) if owner != &key => {}
                _ => Self::take_size(live, key, fit)?,
            }
            Ok(())
        })
    }

    fn detach_key(live: &mut Live, key: &ViewKey) -> Result<(), TerminalError> {
        if !live.views.contains_key(key) {
            return Ok(());
        }
        live.running
            .send(EngineCommand::Detach { key: key.clone() })?;
        Self::forget_view(live, key);
        Ok(())
    }

    fn forget_view(live: &mut Live, key: &ViewKey) {
        live.views.remove(key);
        if live.size_owner.as_ref() == Some(key) {
            live.size_owner = None;
        }
    }

    fn detach(&self, link: &TerminalLink, id: &str, view: &str) -> Result<(), TerminalError> {
        self.with_terminal_tx(id, || {
            let key = link.key(view);
            self.with_terminal(&link.owner, id, |live| Self::detach_key(live, &key))
        })
    }

    fn input(&self, owner: &TerminalOwner, id: &str, bytes: Vec<u8>) -> Result<(), TerminalError> {
        self.with_terminal(owner, id, |live| {
            if live.entry.ended.is_some() {
                return Err(TerminalError::NotFound);
            }
            live.running.send(EngineCommand::Input(bytes))
        })
    }

    fn history(
        &self,
        link: &TerminalLink,
        id: &str,
        view: &str,
        start: u64,
        count: u16,
    ) -> Result<(), TerminalError> {
        let key = link.key(view);
        self.with_terminal(&link.owner, id, |live| {
            if !live.views.contains_key(&key) {
                return Err(TerminalError::NotFound);
            }
            live.running
                .send(EngineCommand::History { key, start, count })
        })
    }

    fn disconnect(&self, connection: u64) {
        let mut hub = self.lock();
        hub.links.remove(&connection);
        for live in &mut hub.terminals {
            let keys: Vec<ViewKey> = live
                .views
                .keys()
                .filter(|key| key.connection == connection)
                .cloned()
                .collect();
            for key in keys {
                let _ = live
                    .running
                    .send(EngineCommand::Detach { key: key.clone() });
                Self::forget_view(live, &key);
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn resize_for_test(
        &self,
        owner: &TerminalOwner,
        id: &str,
        fit: GridSize,
    ) -> Result<(), TerminalError> {
        self.with_terminal_tx(id, || {
            self.with_terminal(owner, id, |live| {
                live.running.send(EngineCommand::Resize(fit))?;
                live.size = fit;
                Ok(())
            })
        })
    }

    #[cfg(test)]
    pub(crate) fn attach_for_test(
        &self,
        owner: &TerminalOwner,
        id: &str,
        view: &str,
    ) -> Result<(), TerminalError> {
        self.with_terminal_tx(id, || {
            let (out, _output) = super::super::view_queue(1);
            self.with_terminal(owner, id, |live| {
                let key = ViewKey {
                    connection: 1,
                    view: view.to_owned(),
                };
                live.running.send(EngineCommand::Attach {
                    key: key.clone(),
                    out,
                })?;
                live.views.insert(key, GridSize { cols: 80, rows: 24 });
                Ok(())
            })
        })
    }

    pub fn size_of(&self, owner: &TerminalOwner, id: &str) -> Option<(Option<ViewKey>, GridSize)> {
        self.with_terminal(owner, id, |live| Ok((live.size_owner.clone(), live.size)))
            .ok()
    }
}

pub struct TerminalLink {
    hub: std::sync::Weak<TerminalHub>,
    connection: u64,
    owner: TerminalOwner,
    by: TerminalOwner,
    out: super::super::ViewSender,
    listed: Arc<watch::Sender<u64>>,
    listening: AtomicBool,
}

impl TerminalLink {
    fn key(&self, view: &str) -> ViewKey {
        ViewKey {
            connection: self.connection,
            view: view.to_owned(),
        }
    }

    pub fn hub(&self) -> Result<Arc<TerminalHub>, TerminalError> {
        self.hub.upgrade().ok_or(TerminalError::Unavailable)
    }

    pub fn owner(&self) -> &TerminalOwner {
        &self.owner
    }

    pub fn list(&self) -> Result<Vec<TerminalEntry>, TerminalError> {
        let hub = self.hub()?;
        if !self.listening.swap(true, Ordering::AcqRel) {
            hub.lock().links.insert(
                self.connection,
                (self.owner.clone(), Arc::clone(&self.listed)),
            );
        }
        Ok(hub.list(&self.owner))
    }

    pub fn open(
        &self,
        request: OpenRequest,
        shell: PathBuf,
    ) -> Result<TerminalEntry, TerminalError> {
        self.hub()?.open(request, shell)
    }

    pub fn attach(&self, id: &str, view: &str, fit: GridSize) -> Result<(), TerminalError> {
        self.hub()?.attach(self, id, view, fit)
    }

    pub(in super::super) fn look(&self, id: &str, view: &str) -> Result<(), TerminalError> {
        self.hub()?.look(self, id, view)
    }

    pub fn focus(&self, id: &str, view: &str, fit: GridSize) -> Result<(), TerminalError> {
        self.hub()?.focus(self, id, view, fit)
    }

    pub fn fit(&self, id: &str, view: &str, fit: GridSize) -> Result<(), TerminalError> {
        self.hub()?.fit(self, id, view, fit)
    }

    pub fn detach(&self, id: &str, view: &str) -> Result<(), TerminalError> {
        self.hub()?.detach(self, id, view)
    }

    pub fn input(&self, id: &str, bytes: Vec<u8>) -> Result<(), TerminalError> {
        self.hub()?.input(&self.owner, id, bytes)
    }

    pub fn history(
        &self,
        id: &str,
        view: &str,
        start: u64,
        count: u16,
    ) -> Result<(), TerminalError> {
        self.hub()?.history(self, id, view, start, count)
    }

    pub fn close(&self, id: &str) -> Result<(), TerminalError> {
        self.hub()?.close_as(&self.owner, &self.by, id)
    }

    pub fn rename(&self, id: &str, title: String) -> Result<(), TerminalError> {
        self.hub()?.rename_as(&self.owner, &self.by, id, title)
    }
}

impl Drop for TerminalLink {
    fn drop(&mut self) {
        if let Some(hub) = self.hub.upgrade() {
            hub.disconnect(self.connection);
        }
    }
}

pub struct TerminalSignals {
    output: super::super::ViewReceiver,
    listed: Option<watch::Receiver<u64>>,
}

impl TerminalSignals {
    pub async fn recv(&mut self) -> Option<TerminalSignal> {
        loop {
            let Some(listed) = self.listed.as_mut() else {
                return self.output.recv().await;
            };
            tokio::select! {
                biased;
                changed = listed.changed() => match changed {
                    Ok(()) => return Some(TerminalSignal::Listed),
                    Err(_) => self.listed = None,
                },
                signal = self.output.recv() => return signal,
            }
        }
    }

    pub fn try_recv(&mut self) -> Option<TerminalSignal> {
        if let Some(listed) = self.listed.as_mut() {
            if listed.has_changed().unwrap_or(false) {
                listed.borrow_and_update();
                return Some(TerminalSignal::Listed);
            }
        }
        self.output.try_recv()
    }
}
