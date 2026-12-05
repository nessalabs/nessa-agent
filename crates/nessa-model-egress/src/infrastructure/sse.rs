#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct SseEvent {
    pub event: String,
    pub data: String,
}

#[derive(Default)]
pub(crate) struct SseReader {
    line: Vec<u8>,
    pending_cr: bool,
    started: bool,
    event: String,
    data: String,
    has_data: bool,
}

const BOM: &[u8] = "\u{feff}".as_bytes();

impl SseReader {
    pub fn push(&mut self, bytes: &[u8], events: &mut Vec<SseEvent>) {
        for &byte in bytes {
            if self.pending_cr {
                self.pending_cr = false;
                if byte == b'\n' {
                    continue;
                }
            }
            match byte {
                b'\r' => {
                    self.pending_cr = true;
                    self.end_line(events);
                }
                b'\n' => self.end_line(events),
                other => self.line.push(other),
            }
        }
    }

    fn end_line(&mut self, events: &mut Vec<SseEvent>) {
        let mut line = std::mem::take(&mut self.line);
        if !self.started {
            self.started = true;
            if line.starts_with(BOM) {
                line.drain(..BOM.len());
            }
        }
        if line.is_empty() {
            if self.has_data {
                let mut data = std::mem::take(&mut self.data);
                if data.ends_with('\n') {
                    data.pop();
                }
                events.push(SseEvent {
                    event: std::mem::take(&mut self.event),
                    data,
                });
            } else {
                self.event.clear();
                self.data.clear();
            }
            self.has_data = false;
            return;
        }
        if line[0] == b':' {
            return;
        }
        let text = String::from_utf8_lossy(&line);
        let (field, value) = match text.find(':') {
            Some(at) => {
                let value = &text[at + 1..];
                (&text[..at], value.strip_prefix(' ').unwrap_or(value))
            }
            None => (text.as_ref(), ""),
        };
        match field {
            "event" => self.event = value.to_owned(),
            "data" => {
                self.data.push_str(value);
                self.data.push('\n');
                self.has_data = true;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(chunks: &[&[u8]]) -> Vec<SseEvent> {
        let mut reader = SseReader::default();
        let mut events = Vec::new();
        for chunk in chunks {
            reader.push(chunk, &mut events);
        }
        events
    }

    #[test]
    fn events_split_on_every_line_ending_and_any_chunk_boundary() {
        let whole: &[u8] =
            b"\xef\xbb\xbfevent: a\r\ndata: {\"x\":1}\r\n\r\n: comment\nevent:b\ndata:one\ndata: two\n\nevent: c\rdata: three\r\r";
        let expected = vec![
            SseEvent {
                event: "a".into(),
                data: "{\"x\":1}".into(),
            },
            SseEvent {
                event: "b".into(),
                data: "one\ntwo".into(),
            },
            SseEvent {
                event: "c".into(),
                data: "three".into(),
            },
        ];
        assert_eq!(read(&[whole]), expected);
        for split in 0..whole.len() {
            assert_eq!(
                read(&[&whole[..split], &whole[split..]]),
                expected,
                "split at {split}"
            );
        }
        let bytes: Vec<&[u8]> = whole.chunks(1).collect();
        assert_eq!(read(&bytes), expected);
    }

    #[test]
    fn an_event_without_a_blank_line_is_not_dispatched() {
        assert!(read(&[b"event: a\ndata: x\n"]).is_empty());
        assert!(read(&[b"event: a\n\n"]).is_empty());
    }
}
