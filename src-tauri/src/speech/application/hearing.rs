use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};

use super::SpeechModel;
use crate::speech::domain::{HeardWords, NotHeard};

pub type Hears = Pin<Box<dyn Future<Output = Result<HeardWords, NotHeard>> + Send>>;

pub trait Listening: Send + Sync {
    fn hear(&self, samples: Vec<f32>) -> Hears;
    fn finish(&self, samples: Vec<f32>) -> Hears;
}

pub trait Listener: Send + Sync {
    fn listen(&self, model: PathBuf) -> Result<Arc<dyn Listening>, NotHeard>;
}

struct Attempt {
    window: String,
    token: String,
    listening: Arc<dyn Listening>,
}

pub struct Hearing {
    model: Arc<SpeechModel>,
    listener: Arc<dyn Listener>,
    attempt: Mutex<Option<Attempt>>,
}

impl Hearing {
    pub fn new(model: Arc<SpeechModel>, listener: Arc<dyn Listener>) -> Self {
        Self {
            model,
            listener,
            attempt: Mutex::new(None),
        }
    }

    fn attempt(&self) -> MutexGuard<'_, Option<Attempt>> {
        self.attempt.lock().unwrap_or_else(|held| held.into_inner())
    }

    pub fn open(&self, window: &str, token: String) -> Result<(), NotHeard> {
        let placed = self.model.placed().ok_or(NotHeard::NoModel)?;
        let listening = self.listener.listen(placed)?;
        *self.attempt() = Some(Attempt {
            window: window.to_owned(),
            token,
            listening,
        });
        Ok(())
    }

    fn listening(&self, token: &str) -> Result<Arc<dyn Listening>, NotHeard> {
        self.attempt()
            .as_ref()
            .filter(|attempt| attempt.token == token)
            .map(|attempt| Arc::clone(&attempt.listening))
            .ok_or(NotHeard::NotOpen)
    }

    pub async fn hear(&self, token: &str, samples: Vec<f32>) -> Result<HeardWords, NotHeard> {
        let heard = self.listening(token)?.hear(samples).await;
        self.answered(token, heard)
    }

    pub async fn finish(&self, token: &str, samples: Vec<f32>) -> Result<HeardWords, NotHeard> {
        let listening = self.listening(token)?;
        self.stop(token);
        let heard = listening.finish(samples).await;
        self.answered(token, heard)
    }

    fn answered(
        &self,
        token: &str,
        heard: Result<HeardWords, NotHeard>,
    ) -> Result<HeardWords, NotHeard> {
        match heard {
            Err(NotHeard::NoModel) => {
                self.stop(token);
                self.model.unreadable();
            }
            Err(_) => self.stop(token),
            Ok(_) => {}
        }
        heard
    }

    pub fn stop(&self, token: &str) {
        let mut attempt = self.attempt();
        if attempt.as_ref().is_some_and(|held| held.token == token) {
            *attempt = None;
        }
    }

    pub fn page_reloading(&self, window: &str) {
        let mut attempt = self.attempt();
        if attempt.as_ref().is_some_and(|held| held.window == window) {
            *attempt = None;
        }
    }
}
