//! Ownership of live native children. A failed create never reserves a key;
//! a failed close returns the still-owned handle so cleanup can be retried.
use super::{website, Action, Bounds, Reply};
use std::{
    collections::HashMap,
    panic::{catch_unwind, AssertUnwindSafe},
};
use tauri::Url;

pub(super) trait NativeBrowser {
    type Parent;
    type View;
    fn create(
        &self,
        parent: &Self::Parent,
        key: &str,
        url: &Url,
        bounds: Option<Bounds>,
        tab: Option<String>,
        private: bool,
    ) -> Result<Self::View, String>;
    fn navigate(&self, view: &Self::View, url: &Url) -> Result<Reply, String>;
    fn refusal(&self, view: &Self::View) -> Option<&'static str>;
    fn perform(&self, view: &Self::View, action: Action) -> Result<Reply, String>;
    fn close(&self, view: Self::View) -> Result<(), (Self::View, String)>;
    #[cfg(unix)]
    fn load_direct(&self, view: &Self::View, url: &str) -> Result<(), String> {
        let _ = (view, url);
        Err("The native browser operation failed".to_owned())
    }
}

pub(super) struct Children<B: NativeBrowser> {
    backend: B,
    live: HashMap<String, B::View>,
}

impl<B: NativeBrowser> Children<B> {
    pub(super) fn new(backend: B) -> Self {
        Self {
            backend,
            live: HashMap::new(),
        }
    }

    pub(super) fn apply(
        &mut self,
        parent: &B::Parent,
        key: String,
        action: Action,
    ) -> Result<Reply, String> {
        match action {
            Action::Show {
                url,
                bounds,
                tab,
                private,
            } => {
                if self.live.contains_key(&key) {
                    return Err("Browser view already exists".into());
                }
                let url = website(&url)?;
                let child = native_call(&key, || {
                    self.backend
                        .create(parent, &key, &url, bounds, tab, private)
                })??;
                let blocked = self
                    .backend
                    .refusal(&child)
                    .map(|message| (url.to_string(), message));
                self.live.insert(key, child);
                if let Some((address, message)) = blocked {
                    return Ok((Some(super::Page::blocked(address, message)), None));
                }
            }
            Action::Close => self.close(&key)?,
            Action::Publish { .. } => {}
            action => {
                let child = self.live.get(&key).ok_or("Browser pane closed")?;
                let result = match action {
                    Action::Navigate { url } => {
                        let url = website(&url)?;
                        native_call(&key, || self.backend.navigate(child, &url))
                    }
                    other => native_call(&key, || self.backend.perform(child, other)),
                };
                match result {
                    Ok(reply) => return reply,
                    Err(failure) => {
                        self.close(&key)?;
                        return Err(failure);
                    }
                }
            }
        }
        Ok((None, None))
    }

    fn close(&mut self, key: &str) -> Result<(), String> {
        if let Some(child) = self.live.remove(key) {
            if let Err((child, error)) = native_call(key, || self.backend.close(child))? {
                self.live.insert(key.to_owned(), child);
                return Err(error);
            }
        }
        Ok(())
    }

    pub(super) fn is_clear(&self) -> bool {
        self.live.is_empty()
    }

    pub(super) fn backend(&self) -> &B {
        &self.backend
    }

    pub(super) fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    #[cfg(unix)]
    pub(super) fn load_key(&self, key: &str, url: &str) -> Result<(), String> {
        let child = self
            .live
            .get(key)
            .ok_or_else(|| "Browser pane closed".to_owned())?;
        self.backend.load_direct(child, url)
    }

    pub(super) fn child_mut(&mut self, key: &str) -> Option<&mut B::View> {
        self.live.get_mut(key)
    }

    pub(super) fn with_view<T>(&self, key: &str, visit: impl FnOnce(&B::View) -> T) -> Option<T> {
        self.live.get(key).map(visit)
    }

    pub(super) fn keys(&self) -> Vec<String> {
        self.live.keys().cloned().collect()
    }

    #[cfg(unix)]
    pub(super) fn contains(&self, key: &str) -> bool {
        self.live.contains_key(key)
    }

    pub(super) fn close_all(&mut self) -> Result<(), String> {
        let mut failure = None;
        for key in self.live.keys().cloned().collect::<Vec<_>>() {
            if let Err(error) = self.close(&key) {
                failure = Some(error);
            }
        }
        failure.map_or(Ok(()), Err)
    }
}

fn native_call<T>(key: &str, operation: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(operation)).map_err(|_| {
        tracing::error!(browser_key = %key, "native browser operation panicked");
        "The native browser operation failed".to_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    struct Fake {
        fail: Cell<&'static str>,
        closes: Cell<usize>,
    }
    impl NativeBrowser for &Fake {
        type Parent = ();
        type View = String;
        fn create(
            &self,
            _: &(),
            _: &str,
            url: &Url,
            _: Option<Bounds>,
            _: Option<String>,
            _: bool,
        ) -> Result<String, String> {
            if self.fail.get() == "create" {
                return Err("create failed".into());
            }
            Ok(url.path().to_owned())
        }
        fn navigate(&self, _: &String, _: &Url) -> Result<Reply, String> {
            if self.fail.get() == "navigate" {
                Err("navigate failed".into())
            } else {
                Ok((None, None))
            }
        }
        fn refusal(&self, _: &String) -> Option<&'static str> {
            None
        }
        fn perform(&self, view: &String, _: Action) -> Result<Reply, String> {
            if self.fail.get() == "panic-read" && view == "/a" {
                panic!("simulated native failure");
            }
            Ok((None, None))
        }
        fn close(&self, view: String) -> Result<(), (String, String)> {
            if self.fail.get() == "panic-close" && view == "/a" {
                panic!("simulated close failure");
            }
            if self.fail.get() == view {
                return Err((view, "close failed".into()));
            }
            self.closes.set(self.closes.get() + 1);
            Ok(())
        }
    }
    fn show(path: &str) -> Action {
        Action::Show {
            url: format!("http://localhost/{path}"),
            bounds: None,
            tab: None,
            private: false,
        }
    }

    #[test]
    fn failed_create_can_retry_and_failed_navigation_leaves_the_same_child_closable() {
        let fake = Fake {
            fail: Cell::new("create"),
            closes: Cell::new(0),
        };
        let mut children = Children::new(&fake);
        assert_eq!(
            children.apply(&(), "a".into(), show("a")).err().as_deref(),
            Some("create failed")
        );
        fake.fail.set("");
        assert!(children.apply(&(), "a".into(), show("a")).is_ok());
        fake.fail.set("navigate");
        assert_eq!(
            children
                .apply(
                    &(),
                    "a".into(),
                    Action::Navigate {
                        url: "https://localhost/b".into()
                    }
                )
                .err()
                .as_deref(),
            Some("navigate failed")
        );
        assert!(children
            .apply(&(), "a".into(), show("replacement"))
            .is_err());
        assert!(children.apply(&(), "a".into(), Action::Close).is_ok());
        assert!(children.apply(&(), "a".into(), Action::Close).is_ok());
        assert_eq!(fake.closes.get(), 1);
    }

    #[test]
    fn a_native_panic_retires_only_its_child_and_cleanup_survives_a_close_panic() {
        let fake = Fake {
            fail: Cell::new("panic-read"),
            closes: Cell::new(0),
        };
        let mut children = Children::new(&fake);
        for key in ["a", "b"] {
            assert!(children.apply(&(), key.into(), show(key)).is_ok());
        }
        assert!(children.apply(&(), "a".into(), Action::Read).is_err());
        assert!(children.apply(&(), "b".into(), Action::Read).is_ok());
        assert!(children.apply(&(), "a".into(), show("a")).is_ok());
        fake.fail.set("panic-close");
        assert!(children.close_all().is_err());
        assert!(children.live.is_empty());
        assert_eq!(fake.closes.get(), 2);
    }

    #[test]
    fn cleanup_continues_after_a_failure_and_retries_only_the_still_owned_child() {
        let fake = Fake {
            fail: Cell::new("/a"),
            closes: Cell::new(0),
        };
        let mut children = Children::new(&fake);
        for key in ["a", "b"] {
            assert!(children.apply(&(), key.into(), show(key)).is_ok());
        }
        assert_eq!(children.close_all().err().as_deref(), Some("close failed"));
        assert_eq!(fake.closes.get(), 1);
        assert!(children
            .apply(&(), "a".into(), show("replacement"))
            .is_err());
        fake.fail.set("");
        assert!(children.close_all().is_ok());
        assert!(children.close_all().is_ok());
        assert_eq!(fake.closes.get(), 2);
    }
}
