use super::{ProgramStatus, ResumeChange, StartSpec};
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};

pub const MAX_FRAME_BYTES: usize = 64 * 1024;
pub const MAX_SOCKET_PATH: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Envelope {
    pub generation: u64,
    pub message: HelperMessage,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HelperMessage {
    Ready,
    Inventory {
        sessions: Vec<InventorySession>,
    },
    Shutdown,
    Open {
        id: String,
        spec: Box<StartSpec>,
    },
    Opened {
        id: String,
    },
    OpenFailed {
        id: String,
        reason: String,
    },
    Attach {
        id: String,
        connection: u64,
        view: String,
    },
    Detach {
        id: String,
        connection: u64,
        view: String,
    },
    Input {
        id: String,
        bytes: Vec<u8>,
    },
    Resize {
        id: String,
        cols: u16,
        rows: u16,
    },
    History {
        id: String,
        connection: u64,
        view: String,
        start: u64,
        count: u16,
    },
    Close {
        id: String,
    },
    Saturated {
        id: String,
        connection: u64,
        view: String,
    },
    Output {
        id: String,
        connection: u64,
        view: String,
        messages: Vec<serde_json::Value>,
    },
    Exited {
        id: String,
        status: Option<i32>,
        program_status: Option<ProgramStatus>,
    },
    ThreadEnded {
        id: String,
    },
    ProgramStatus {
        id: String,
        status: Option<ProgramStatus>,
    },
    Resume {
        id: String,
        change: ResumeChange,
    },
    Fail {
        id: String,
    },
}

/// Whether a session the helper still knows is running.
///
/// An exit with no status (`Exited { status: None }`) is still an exit.
/// `Running` is the only state `resume_saved` may leave in place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SessionLife {
    Running,
    Exited { status: Option<i32> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventorySession {
    pub id: String,
    pub spec: StartSpec,
    pub life: SessionLife,
}

pub fn encode(generation: u64, message: &HelperMessage) -> io::Result<Vec<u8>> {
    let body = serde_json::to_vec(&Envelope {
        generation,
        message: message.clone(),
    })
    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if body.len() > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "terminal helper frame exceeds 64 KiB",
        ));
    }
    let mut frame = Vec::with_capacity(4 + body.len());
    frame.extend_from_slice(&(body.len() as u32).to_be_bytes());
    frame.extend_from_slice(&body);
    Ok(frame)
}

pub fn write_frame(
    writer: &mut impl Write,
    generation: u64,
    message: &HelperMessage,
) -> io::Result<()> {
    let frame = encode(generation, message)?;
    writer.write_all(&frame)?;
    writer.flush()?;
    Ok(())
}

pub fn read_frame(reader: &mut impl Read) -> io::Result<Envelope> {
    let mut length_bytes = [0u8; 4];
    reader.read_exact(&mut length_bytes)?;
    let length = u32::from_be_bytes(length_bytes) as usize;
    if length > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "terminal helper frame exceeds 64 KiB",
        ));
    }
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body)?;
    serde_json::from_slice(&body).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

pub fn raw_message(text: String) -> Option<serde_json::Value> {
    serde_json::from_str(&text).ok()
}

pub fn ended_messages() -> [String; 2] {
    [
        serde_json::json!({
            "Error": { "v": 1, "message": "terminal helper stopped" }
        })
        .to_string(),
        serde_json::json!({
            "Exit": { "v": 1, "status": null }
        })
        .to_string(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::{GridSize, TerminalKind};
    use std::io::Cursor;
    use std::path::PathBuf;

    fn spec() -> StartSpec {
        StartSpec {
            folder: PathBuf::from("/tmp"),
            shell: PathBuf::from("/bin/sh"),
            kind: TerminalKind::Shell,
            size: GridSize { cols: 80, rows: 24 },
            resume_token: None,
            resume: None,
            identity: None,
        }
    }

    #[test]
    fn a_frame_round_trips() {
        let message = HelperMessage::Open {
            id: "t1".into(),
            spec: Box::new(spec()),
        };
        let bytes = encode(7, &message).unwrap();
        let envelope = read_frame(&mut Cursor::new(bytes)).unwrap();
        assert_eq!(envelope.generation, 7);
        assert_eq!(envelope.message, message);
    }

    #[test]
    fn a_quoted_frame_stays_inside_the_socket_budget() {
        let frame = format!("\"{}\"", "\\\\".repeat((48 * 1024 - 2) / 2));
        assert!(frame.len() <= 48 * 1024);
        let message = HelperMessage::Output {
            id: "t".into(),
            connection: 1,
            view: "pane".into(),
            messages: vec![raw_message(frame).unwrap()],
        };
        let bytes = encode(1, &message).unwrap();
        assert!(bytes.len() <= MAX_FRAME_BYTES);
        let envelope = read_frame(&mut Cursor::new(bytes)).unwrap();
        let HelperMessage::Output { messages, .. } = envelope.message else {
            panic!("output did not round-trip");
        };
        let text = serde_json::to_string(&messages[0]).unwrap();
        assert!(text.contains('\\'));
        assert!(text.len() <= 48 * 1024);
    }

    #[test]
    fn a_length_past_the_budget_is_refused() {
        let mut bytes = (MAX_FRAME_BYTES as u32 + 1).to_be_bytes().to_vec();
        bytes.extend(std::iter::repeat_n(0, 8));
        let error = read_frame(&mut Cursor::new(bytes)).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }
}
