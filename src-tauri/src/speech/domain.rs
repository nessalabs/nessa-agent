const SOURCE: &str = "https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models";

pub const SPOKEN_LANGUAGE: &str = "en";
pub const SAMPLES_A_SECOND: usize = 16_000;
pub const LARGEST_SOUND_BYTES: usize = 60 * SAMPLES_A_SECOND * 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelFile {
    pub name: &'static str,
    pub address: String,
    pub packed_bytes: u64,
    pub sha256: &'static str,
    pub bytes: u64,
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
                packed_bytes: 32_201_841,
                sha256: "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20",
                bytes: 36_923_569,
            },
            voice: ModelFile {
                name: "voice.onnx",
                address: format!("{SOURCE}/silero_vad.onnx.gz"),
                packed_bytes: 1_936_861,
                sha256: "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
                bytes: 2_204_103,
            },
        }
    }

    pub fn each(&self) -> [&ModelFile; 2] {
        [&self.recognizer, &self.voice]
    }

    pub fn total(&self) -> u64 {
        self.each().iter().map(|file| file.packed_bytes).sum()
    }

    pub fn folder(&self) -> String {
        format!(
            "{}-{}",
            &self.recognizer.sha256[..12],
            &self.voice.sha256[..12]
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotFetched {
    Unreachable,
    Damaged,
    NotWritten,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeechModelState {
    Missing { problem: Option<NotFetched> },
    Getting { received: u64, total: u64 },
    Ready,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeardWords {
    pub settled: String,
    pub open: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotHeard {
    NoModel,
    NotOpen,
    Malformed,
    Failed,
}

pub fn samples(sound: &[u8]) -> Result<Vec<f32>, NotHeard> {
    let (pairs, rest) = sound.as_chunks::<2>();
    if sound.len() > LARGEST_SOUND_BYTES || !rest.is_empty() {
        return Err(NotHeard::Malformed);
    }
    Ok(pairs
        .iter()
        .map(|pair| f32::from(i16::from_le_bytes(*pair)) / 32_768.0)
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
        assert_eq!(pinned.total(), 34_138_702);
    }
}
