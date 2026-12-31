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
    attempts: Mutex<Vec<Attempt>>,
}

impl Hearing {
    pub fn new(model: Arc<SpeechModel>, listener: Arc<dyn Listener>) -> Self {
        Self {
            model,
            listener,
            attempts: Mutex::default(),
        }
    }

    fn attempts(&self) -> MutexGuard<'_, Vec<Attempt>> {
        self.attempts
            .lock()
            .unwrap_or_else(|held| held.into_inner())
    }

    pub fn open(&self, window: &str, token: String) -> Result<Vec<String>, NotHeard> {
        let placed = self.model.placed().ok_or(NotHeard::NoModel)?;
        let listening = self.listener.listen(placed)?;
        let mut attempts = self.attempts();
        attempts.retain(|attempt| attempt.window != window);
        let elsewhere = attempts
            .iter()
            .map(|attempt| attempt.window.clone())
            .collect();
        attempts.push(Attempt {
            window: window.to_owned(),
            token,
            listening,
        });
        Ok(elsewhere)
    }

    fn listening(&self, token: &str) -> Result<Arc<dyn Listening>, NotHeard> {
        self.attempts()
            .iter()
            .find(|attempt| attempt.token == token)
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
        self.attempts().retain(|attempt| attempt.token != token);
    }

    pub fn page_reloading(&self, window: &str) {
        self.attempts().retain(|attempt| attempt.window != window);
    }
}
