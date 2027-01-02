use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

use tinyasr::{Event, Models, Options, Session, Word};
use tokio::sync::oneshot;

use crate::speech::application::{Hears, Listener, Listening};
use crate::speech::domain::{HeardWords, NotHeard, SpeechFiles, SPOKEN_LANGUAGE};

const MOST_THREADS: usize = 4;

pub struct TinyAsr;

struct Sound {
    samples: Vec<f32>,
    last: bool,
    answer: oneshot::Sender<Result<HeardWords, NotHeard>>,
}

struct Worker(Sender<Sound>);

impl Worker {
    fn say(&self, samples: Vec<f32>, last: bool) -> Hears {
        let (answer, answered) = oneshot::channel();
        let sent = self.0.send(Sound {
            samples,
            last,
            answer,
        });
        Box::pin(async move {
            sent.map_err(|_| NotHeard::Failed)?;
            answered.await.unwrap_or(Err(NotHeard::Failed))
        })
    }
}

impl Listening for Worker {
    fn hear(&self, samples: Vec<f32>) -> Hears {
        self.say(samples, false)
    }

    fn finish(&self, samples: Vec<f32>) -> Hears {
        self.say(samples, true)
    }
}

impl Listener for TinyAsr {
    fn listen(&self, model: PathBuf) -> Result<Arc<dyn Listening>, NotHeard> {
        let (sounds, heard) = channel();
        std::thread::Builder::new()
            .name("speech".into())
            .spawn(move || listen(&model, &heard))
            .map_err(|_| NotHeard::Failed)?;
        Ok(Arc::new(Worker(sounds)))
    }
}

fn load(folder: &Path) -> Result<Models, &'static str> {
    let files = SpeechFiles::pinned();
    let mut models = Models::load_file(
        folder.join(files.recognizer.name),
        folder.join(files.voice.name),
    )?;
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    models.set_threads(cores.min(MOST_THREADS));
    Ok(models)
}

fn refuse(sounds: &Receiver<Sound>, reason: NotHeard) {
    for sound in sounds {
        let _ = sound.answer.send(Err(reason));
    }
}

fn listen(folder: &Path, sounds: &Receiver<Sound>) {
    let models = match load(folder) {
        Ok(models) => models,
        Err(error) => {
            crate::host_log::warn(format!("the speech model was not read: {error}"));
            return refuse(sounds, NotHeard::NoModel);
        }
    };
    let mut session = match Session::new(&models, SPOKEN_LANGUAGE, Options::default()) {
        Ok(session) => session,
        Err(error) => {
            crate::host_log::warn(format!("the speech model was not used: {error}"));
            return refuse(sounds, NotHeard::Failed);
        }
    };
    let mut words = HeardWords::default();
    for sound in sounds {
        heard(&mut words, session.push(&sound.samples));
        if sound.last {
            heard(&mut words, session.finish());
        }
        let _ = sound.answer.send(Ok(words.clone()));
        if sound.last {
            return;
        }
    }
}

fn join(line: &mut String, words: &[Word]) {
    for word in words {
        if !word.join && !line.is_empty() {
            line.push(' ');
        }
        line.push_str(&word.text);
    }
}

fn heard(words: &mut HeardWords, events: Vec<Event>) {
    for event in events {
        match event {
            Event::Commit(settled) => join(&mut words.settled, &settled),
            Event::Replace(settled) => {
                words.settled.clear();
                join(&mut words.settled, &settled);
            }
            Event::Partial { open, tail } => {
                words.open.clear();
                join(&mut words.open, &open);
                join(&mut words.open, &tail);
            }
            Event::Eou { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, join: bool) -> Word {
        Word {
            text: text.into(),
            start: 0.0,
            end: 0.0,
            join,
        }
    }

    #[test]
    fn settled_words_stay_and_open_words_are_replaced() {
        let mut words = HeardWords::default();
        heard(
            &mut words,
            vec![Event::Partial {
                open: vec![word("Check", false)],
                tail: vec![word("the", false)],
            }],
        );
        assert_eq!(words.open, "Check the");
        heard(
            &mut words,
            vec![
                Event::Commit(vec![word("Check", false), word("totals.", false)]),
                Event::Partial {
                    open: vec![],
                    tail: vec![word("Then", false)],
                },
                Event::Commit(vec![word("Go", false), word("on", true)]),
            ],
        );
        assert_eq!(words.settled, "Check totals. Goon");
        assert_eq!(words.open, "Then");
    }

    #[test]
    fn a_model_that_cannot_be_read_is_said_to_be_missing() {
        let folder = std::env::temp_dir().join("nessa-no-speech-model");
        let listening = TinyAsr.listen(folder).unwrap();
        let answer = tauri::async_runtime::block_on(listening.hear(vec![0.0; 160]));
        assert_eq!(answer, Err(NotHeard::NoModel));
    }
}
