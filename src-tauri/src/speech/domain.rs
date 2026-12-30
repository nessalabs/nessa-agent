use serde::Serialize;

const SOURCE: &str = "https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models";

pub const SPOKEN_LANGUAGE: &str = "en";
pub const SAMPLES_A_SECOND: usize = 16_000;
pub const LARGEST_SOUND_BYTES: usize = 60 * SAMPLES_A_SECOND * 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelFile {
    pub name: &'static str,
    pub address: String,
    pub bytes: u64,
    pub sha256: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeechFiles {
    pub recognizer: ModelFile,
    pub voice: ModelFile,
}

impl SpeechFiles {
    pub fn pinned() -> Self {
        Self {
            recognizer: ModelFile {
                name: "recognizer.tzf",
                address: format!("{SOURCE}/en-es-it-pt.tzf.gz"),
                bytes: 36_923_569,
                sha256: "93d31b5893148bc52012611ad0075fd84d1b51eee5b32bac8fca39fa1c8afdf3",
            },
            voice: ModelFile {
                name: "voice.onnx",
                address: format!("{SOURCE}/silero_vad.onnx.gz"),
                bytes: 2_204_103,
                sha256: "f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31",
            },
        }
    }

    pub fn each(&self) -> [&ModelFile; 2] {
        [&self.recognizer, &self.voice]
    }

    pub fn total(&self) -> u64 {
        self.each().iter().map(|file| file.bytes).sum()
    }

    pub fn folder(&self) -> String {
        format!(
            "{}-{}",
            &self.recognizer.sha256[..12],
            &self.voice.sha256[..12]
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotFetched {
    Unreachable,
    Damaged,
    NotWritten,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SpeechModelState {
    Missing { problem: Option<NotFetched> },
    Getting { received: u64, total: u64 },
    Ready,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct HeardWords {
    pub settled: String,
    pub open: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotHeard {
    NoModel,
    NotOpen,
    Malformed,
    Failed,
}

pub fn samples(sound: &[u8]) -> Result<Vec<f32>, NotHeard> {
    if sound.len() > LARGEST_SOUND_BYTES || sound.len() % 2 != 0 {
        return Err(NotHeard::Malformed);
    }
    Ok(sound
        .chunks_exact(2)
        .map(|pair| f32::from(i16::from_le_bytes([pair[0], pair[1]])) / 32_768.0)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_is_sixteen_bit_and_no_longer_than_one_part() {
        assert_eq!(samples(&[0, 128, 0, 64]), Ok(vec![-1.0, 0.5]));
        assert_eq!(samples(&[1]), Err(NotHeard::Malformed));
        assert_eq!(
            samples(&vec![0; LARGEST_SOUND_BYTES + 2]),
            Err(NotHeard::Malformed)
        );
    }

    #[test]
    fn another_model_gets_another_folder() {
        let pinned = SpeechFiles::pinned();
        let mut other = pinned.clone();
        other.voice.sha256 = other.recognizer.sha256;
        assert_ne!(pinned.folder(), other.folder());
        assert_eq!(pinned.total(), 39_127_672);
    }

    #[test]
    fn the_window_reads_each_state_by_its_kind() {
        let wire = |state| serde_json::to_value(state).unwrap();
        assert_eq!(
            wire(SpeechModelState::Missing {
                problem: Some(NotFetched::NotWritten)
            }),
            serde_json::json!({ "kind": "missing", "problem": "not-written" })
        );
        assert_eq!(
            wire(SpeechModelState::Getting {
                received: 1,
                total: 2
            }),
            serde_json::json!({ "kind": "getting", "received": 1, "total": 2 })
        );
        assert_eq!(
            wire(SpeechModelState::Ready),
            serde_json::json!({ "kind": "ready" })
        );
    }
}
