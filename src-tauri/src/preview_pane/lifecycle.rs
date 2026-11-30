//! Ownership of live native children. A failed create never reserves a key;
//! a failed close returns the still-owned handle so cleanup can be retried.
use super::{website, Action, Bounds, Reply};
use std::collections::HashMap;
use tauri::Url;

pub(super) trait NativeBrowser {
    type Parent;
    type View;
    fn create(
        &self,
        parent: &Self::Parent,
        url: &Url,
        bounds: Option<Bounds>,
    ) -> Result<Self::View, String>;
    fn navigate(&self, view: &Self::View, url: &Url) -> Result<(), String>;
    fn perform(&self, view: &Self::View, action: Action) -> Result<Reply, String>;
    fn close(&self, view: Self::View) -> Result<(), (Self::View, String)>;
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
            Action::Show { url, bounds } => {
                if self.live.contains_key(&key) {
                    return Err("Browser view already exists".into());
                }
                let child = self.backend.create(parent, &website(&url)?, bounds)?;
                self.live.insert(key, child);
            }
            Action::Close => self.close(&key)?,
            action => {
                let child = self.live.get(&key).ok_or("Browser pane closed")?;
                if let Action::Navigate { url } = action {
                    self.backend.navigate(child, &website(&url)?)?;
                } else {
                    return self.backend.perform(child, action);
                }
            }
        }
        Ok((None, None))
    }

    fn close(&mut self, key: &str) -> Result<(), String> {
        if let Some(child) = self.live.remove(key) {
            if let Err((child, error)) = self.backend.close(child) {
                self.live.insert(key.to_owned(), child);
                return Err(error);
            }
        }
        Ok(())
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
        fn create(&self, _: &(), url: &Url, _: Option<Bounds>) -> Result<String, String> {
            if self.fail.get() == "create" {
                return Err("create failed".into());
            }
            Ok(url.path().to_owned())
        }
        fn navigate(&self, _: &String, _: &Url) -> Result<(), String> {
            if self.fail.get() == "navigate" {
                Err("navigate failed".into())
            } else {
                Ok(())
            }
        }
        fn perform(&self, _: &String, _: Action) -> Result<Reply, String> {
            Ok((None, None))
        }
        fn close(&self, view: String) -> Result<(), (String, String)> {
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
