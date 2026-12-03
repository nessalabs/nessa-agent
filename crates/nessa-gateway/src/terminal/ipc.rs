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
        page: u32,
        done: bool,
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

pub fn fit_input(id: &str, bytes: Vec<u8>) -> Vec<HelperMessage> {
    if bytes.is_empty() {
        return vec![HelperMessage::Input {
            id: id.to_owned(),
            bytes,
        }];
    }
    let mut frames = Vec::new();
    let mut offset = 0;
    while offset < bytes.len() {
        let take = largest_input(id, &bytes[offset..]);
        let end = offset + take;
        frames.push(HelperMessage::Input {
            id: id.to_owned(),
            bytes: bytes[offset..end].to_vec(),
        });
        offset = end;
    }
    frames
}

fn largest_input(id: &str, bytes: &[u8]) -> usize {
    let mut low = 1usize;
    let mut high = bytes.len();
    let mut best = 1usize;
    while low <= high {
        let mid = low + (high - low) / 2;
        if input_frame_fits(id, &bytes[..mid]) {
            best = mid;
            low = mid + 1;
        } else if mid == 1 {
            break;
        } else {
            high = mid - 1;
        }
    }
    best
}

fn input_frame_fits(id: &str, bytes: &[u8]) -> bool {
    encode(
        u64::MAX,
        &HelperMessage::Input {
            id: id.to_owned(),
            bytes: bytes.to_vec(),
        },
    )
    .is_ok()
}

pub fn inventory_pages(generation: u64, sessions: Vec<InventorySession>) -> Vec<HelperMessage> {
    let mut pages: Vec<Vec<InventorySession>> = Vec::new();
    let mut batch = Vec::new();
    for session in sessions {
        if !inventory_fits(
            generation,
            pages.len() as u32,
            std::slice::from_ref(&session),
        ) {
            continue;
        }
        if batch.is_empty() {
            batch.push(session);
            continue;
        }
        let mut trial = batch.clone();
        trial.push(session.clone());
        let page = pages.len() as u32;
        if inventory_fits(generation, page, &trial) {
            batch = trial;
        } else {
            pages.push(std::mem::take(&mut batch));
            batch.push(session);
        }
    }
    if !batch.is_empty() {
        pages.push(batch);
    }
    if pages.is_empty() {
        return vec![HelperMessage::Inventory {
            sessions: Vec::new(),
            page: 0,
            done: true,
        }];
    }
    let last = pages.len() - 1;
    pages
        .into_iter()
        .enumerate()
        .map(|(index, sessions)| HelperMessage::Inventory {
            sessions,
            page: index as u32,
            done: index == last,
        })
        .collect()
}

fn inventory_fits(generation: u64, page: u32, sessions: &[InventorySession]) -> bool {
    encode(
        generation,
        &HelperMessage::Inventory {
            sessions: sessions.to_vec(),
            page,
            done: true,
        },
    )
    .is_ok()
}

pub fn extend_inventory(
    current: &mut Vec<InventorySession>,
    page: u32,
    sessions: Vec<InventorySession>,
    done: bool,
) -> bool {
    if page == 0 {
        *current = sessions;
    } else {
        current.extend(sessions);
    }
    done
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
    fn thirty_two_kib_of_input_is_split_into_frames_that_fit() {
        let bytes = vec![b'A'; 32 * 1024];
        let whole = HelperMessage::Input {
            id: "t".into(),
            bytes: bytes.clone(),
        };
        assert!(encode(1, &whole).is_err());
        let frames = fit_input("t", bytes.clone());
        assert!(frames.len() > 1);
        let mut joined = Vec::new();
        for frame in &frames {
            let encoded = encode(u64::MAX, frame).expect("split frame fits");
            assert!(encoded.len() <= 4 + MAX_FRAME_BYTES);
            let HelperMessage::Input { bytes, .. } = frame else {
                panic!("split did not stay input");
            };
            joined.extend_from_slice(bytes);
        }
        assert_eq!(joined, bytes);
    }

    #[test]
    fn a_short_input_stays_one_frame() {
        let frames = fit_input("t", b"hello".to_vec());
        assert_eq!(frames.len(), 1);
        assert!(encode(1, &frames[0]).is_ok());
    }

    #[test]
    fn nine_large_sessions_are_paged_and_the_last_page_completes_the_list() {
        let command = "x".repeat(8 * 1024);
        let sessions: Vec<_> = (0..9)
            .map(|index| InventorySession {
                id: format!("session-{index}"),
                spec: StartSpec {
                    kind: TerminalKind::Run {
                        command: command.clone(),
                    },
                    ..spec()
                },
                life: SessionLife::Running,
            })
            .collect();
        let whole = HelperMessage::Inventory {
            sessions: sessions.clone(),
            page: 0,
            done: true,
        };
        assert!(encode(1, &whole).is_err());
        let pages = inventory_pages(1, sessions.clone());
        assert!(pages.len() > 1);
        let mut joined = Vec::new();
        for (index, page) in pages.iter().enumerate() {
            encode(1, page).expect("inventory page fits");
            let HelperMessage::Inventory {
                sessions,
                page,
                done,
            } = page
            else {
                panic!("page was not inventory");
            };
            assert_eq!(*page, index as u32);
            assert_eq!(*done, index + 1 == pages.len());
            let finished = extend_inventory(&mut joined, *page, sessions.clone(), *done);
            assert_eq!(finished, index + 1 == pages.len());
        }
        assert_eq!(joined, sessions);
    }

    #[test]
    fn an_empty_inventory_is_one_completed_page() {
        let pages = inventory_pages(1, Vec::new());
        assert_eq!(
            pages,
            vec![HelperMessage::Inventory {
                sessions: Vec::new(),
                page: 0,
                done: true,
            }]
        );
    }

    #[test]
    fn a_length_past_the_budget_is_refused() {
        let mut bytes = (MAX_FRAME_BYTES as u32 + 1).to_be_bytes().to_vec();
        bytes.extend(std::iter::repeat_n(0, 8));
        let error = read_frame(&mut Cursor::new(bytes)).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }
}
