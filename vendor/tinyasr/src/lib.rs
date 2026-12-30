
#![cfg_attr(all(not(feature = "std"), not(test)), no_std)]
#![deny(unsafe_code)]

#[macro_use]
extern crate alloc;

mod compat;
mod context;
mod fbank;
mod kernels;
pub mod lid;
mod model;
#[cfg(feature = "c-api")]
mod ffi;
mod file;
#[cfg(all(not(feature = "std"), not(target_arch = "wasm32"), not(test)))]
mod no_std_runtime;
mod onnx;
mod par;
mod pool;
mod session;
mod text;
mod tinypar;
mod vad;
mod zapformer;

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

pub use context::DEFAULT_CONTEXT_SCORE;
pub use file::Transcription;
pub use session::Session;
pub use vad::{Vad, VadState};

pub const SAMPLE_RATE: u32 = 16_000;

pub const DEFAULT_BEAM: usize = 4;

pub fn version() -> u32 {
    10
}

fn one_lang(codes: &[&str], lang: &str) -> Result<usize, String> {
    let lang = lang.trim();
    let same = |a: &str, b: &str| a.len() == b.len() && a.bytes().zip(b.bytes()).all(|(a, b)| a.eq_ignore_ascii_case(&b) || (matches!(a, b'-' | b'_') && matches!(b, b'-' | b'_')));
    let what = if lang.is_empty() {
        "no language given: "
    } else if lang.contains([',', ';', ' ', '|', '+']) {
        "several languages given: "
    } else if let Some(k) = codes.iter().position(|c| same(c, lang)) {
        return Ok(k);
    } else if let Some(k) = codes.iter().position(|c| c.split(['-', '_']).next().is_some_and(|b| same(b, lang))) {
        return Ok(k);
    } else {
        "this model does not have the language given: "
    };
    let mut e = String::from(what);
    e.push_str("tinyasr recognizes in exactly one, of this model's: ");
    e.push_str(&codes.join(", "));
    e.push_str(". To choose among several, run tinylid first (tinylid_detect; Rust: lid::Model::detect) and pass its answer");
    Err(e)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub start: f32,
    pub end: f32,
    pub join: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Commit(Vec<Word>),
    Replace(Vec<Word>),
    Partial { open: Vec<Word>, tail: Vec<Word> },
    Eou { at: f32, p: f32 },
}

pub struct Files<'a> {
    pub asr: &'a [u8],
    pub vad: &'a [u8],
}

pub struct Models {
    asr: model::Model,
    vad: Vad,
    pub(crate) para: Option<tinypar::TinyPar>,
    #[cfg(feature = "std")]
    exec: Option<alloc::sync::Arc<par::Exec>>,
}

impl Models {
    pub fn load(f: Files) -> Result<Models, &'static str> {
        Ok(Models {
            asr: crate::model::Model::from_bytes(f.asr)?,
            vad: Vad::from_onnx(f.vad)?,
            para: None,
            #[cfg(feature = "std")]
            exec: None,
        })
    }

    #[cfg(feature = "std")]
    pub fn load_file(asr: impl AsRef<std::path::Path>, vad: impl AsRef<std::path::Path>) -> Result<Models, &'static str> {
        let vad_bytes = std::fs::read(vad).map_err(|_| "vad file: cannot read")?;
        Ok(Models {
            asr: crate::model::Model::from_file(asr.as_ref())?,
            vad: Vad::from_onnx(&vad_bytes)?,
            para: None,
            exec: None,
        })
    }

    pub fn set_para(&mut self, para: Option<&[u8]>) -> Result<(), &'static str> {
        self.para = match para {
            Some(bytes) if !bytes.is_empty() => Some(tinypar::TinyPar::from_bytes(bytes)?),
            _ => None,
        };
        Ok(())
    }

    #[cfg(feature = "std")]
    pub fn set_para_file(&mut self, para: Option<&std::path::Path>) -> Result<(), &'static str> {
        self.para = match para {
            Some(p) => {
                let bytes = std::fs::read(p).map_err(|_| "para file: cannot read")?;
                if bytes.is_empty() { None } else { Some(tinypar::TinyPar::from_bytes(&bytes)?) }
            }
            None => None,
        };
        Ok(())
    }

    #[cfg(feature = "std")]
    pub fn set_threads(&mut self, threads: usize) {
        self.exec = (threads > 1).then(|| alloc::sync::Arc::new(par::Exec::Pool(par::Pool::new(threads))));
    }

    #[cfg(feature = "std")]
    pub fn set_parallel_for(&mut self, threads: usize, f: impl Fn(usize, &(dyn Fn(usize) + Sync)) + Send + Sync + 'static) {
        self.exec = (threads > 1).then(|| alloc::sync::Arc::new(par::Exec::Host(alloc::boxed::Box::new(f), threads)));
    }

    fn with_threads<R>(&self, body: impl FnOnce() -> R) -> R {
        #[cfg(feature = "std")]
        let r = par::enter(self.exec.as_ref(), body);
        #[cfg(not(feature = "std"))]
        let r = body();
        pool::clear();
        r
    }

    pub fn langs(&self) -> Vec<&str> {
        self.asr.langs.iter().map(|l| l.code.as_str()).collect()
    }

    fn one_lang(&self, lang: &str) -> Result<usize, String> {
        one_lang(&self.langs(), lang)
    }

    fn code(&self, k: usize) -> &str {
        &self.asr.langs[k].code
    }

    pub fn chunk_ms(&self) -> u32 {
        (self.asr.chunk * 20) as u32
    }

    fn eou(&self, turn: &[f32], lang: usize) -> Option<f32> {
        self.asr.full_head(turn, lang).1
    }
}

pub struct Options {
    pub clock: Option<Box<dyn Fn() -> f64>>,
    pub decode_rtf: f32,
    pub beam: usize,
    pub low_cpu: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options { clock: None, decode_rtf: 0.1, beam: DEFAULT_BEAM, low_cpu: false }
    }
}

#[cfg(test)]
mod tests {
    use super::one_lang;

    #[test]
    fn exactly_one_language() {
        let uz = ["en", "uz-Latn", "uz-Latin-Russian", "uz-Cyrl"];
        for (k, c) in uz.iter().enumerate() {
            assert_eq!(one_lang(&uz, c), Ok(k));
        }
        assert_eq!(one_lang(&uz, " UZ_cyrl "), Ok(3));
        assert_eq!(one_lang(&["bg", "sr", "sr_latn"], "sr"), Ok(1));
        assert_eq!(one_lang(&["bg", "sr", "sr_latn"], "sr-Latn"), Ok(2));
        assert_eq!(one_lang(&uz, "uz"), Ok(1));
        assert_eq!(one_lang(&["nl", "no-Bokmål", "no-Nynorsk"], "no"), Ok(1));
        assert_eq!(one_lang(&["fa"], "fa"), Ok(0));
        assert!(one_lang(&["fa"], "").is_err());
        assert!(one_lang(&["fa"], "en").is_err());
        assert!(one_lang(&["fa"], "fa,en").is_err());
    }

    #[test]
    fn several_or_none_point_to_tinylid() {
        let m = ["en", "ru", "uk"];
        for (lang, why) in [("", "no language"), (" ", "no language"), ("en,ru", "several"), ("en ru", "several"), ("en,", "several"), ("de", "does not have"), ("e", "does not have")] {
            let e = one_lang(&m, lang).unwrap_err();
            assert!(e.contains(why) && e.contains("en, ru, uk") && e.contains("tinylid_detect"), "{lang:?}: {e}");
        }
    }
}
