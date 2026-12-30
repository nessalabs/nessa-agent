pub(crate) const MAX_SSE_LINE_BYTES: usize = 1024 * 1024;
pub(crate) const MAX_SSE_EVENT_BYTES: usize = 4 * 1024 * 1024;
pub(crate) const MAX_SSE_STREAM_BYTES: usize = 64 * 1024 * 1024;
pub(crate) const MAX_SSE_EVENTS: usize = 65_536;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct SseEvent {
    pub event: String,
    pub data: String,
}

pub(crate) struct SseReader {
    line: Vec<u8>,
    pending_cr: bool,
    started: bool,
    event: String,
    data: String,
    has_data: bool,
    max_line_bytes: usize,
    max_event_bytes: usize,
    max_stream_bytes: usize,
    max_events: usize,
    stream_bytes: usize,
    emitted_events: usize,
    overflowed: bool,
}

impl Default for SseReader {
    fn default() -> Self {
        Self::with_limits(
            MAX_SSE_LINE_BYTES,
            MAX_SSE_EVENT_BYTES,
            MAX_SSE_STREAM_BYTES,
            MAX_SSE_EVENTS,
        )
    }
}

const BOM: &[u8] = "\u{feff}".as_bytes();

impl SseReader {
    pub fn with_limits(
        max_line_bytes: usize,
        max_event_bytes: usize,
        max_stream_bytes: usize,
        max_events: usize,
    ) -> Self {
        Self {
            line: Vec::new(),
            pending_cr: false,
            started: false,
            event: String::new(),
            data: String::new(),
            has_data: false,
            max_line_bytes,
            max_event_bytes,
            max_stream_bytes,
            max_events,
            stream_bytes: 0,
            emitted_events: 0,
            overflowed: false,
        }
    }

    pub fn overflowed(&self) -> bool {
        self.overflowed
    }

    fn mark_overflow(&mut self) {
        self.overflowed = true;
        self.line = Vec::new();
        self.event = String::new();
        self.data = String::new();
        self.has_data = false;
    }

    pub fn push(&mut self, bytes: &[u8], events: &mut Vec<SseEvent>) {
        if self.overflowed {
            return;
        }
        self.stream_bytes = self.stream_bytes.saturating_add(bytes.len());
        if self.stream_bytes > self.max_stream_bytes {
            self.mark_overflow();
            return;
        }
        for &byte in bytes {
            if self.overflowed {
                return;
            }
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
                other => {
                    if self.line.len() >= self.max_line_bytes {
                        self.mark_overflow();
                        return;
                    }
                    self.line.push(other);
                }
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
                if self.emitted_events >= self.max_events {
                    self.mark_overflow();
                    return;
                }
                self.emitted_events += 1;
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
            "event" => {
                if value.len().saturating_add(self.data.len()) > self.max_event_bytes {
                    self.mark_overflow();
                    return;
                }
                self.event = value.to_owned();
            }
            "data" => {
                let next_len = self
                    .event
                    .len()
                    .saturating_add(self.data.len())
                    .saturating_add(value.len())
                    .saturating_add(1);
                if next_len > self.max_event_bytes {
                    self.mark_overflow();
                    return;
                }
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

    #[test]
    fn enforces_line_event_stream_byte_and_event_count_caps() {
        // Per-line cap
        let mut line_reader = SseReader::with_limits(8, 64, 1024, 16);
        let mut events = Vec::new();
        line_reader.push(b"data: 123456789\n\n", &mut events);
        assert!(line_reader.overflowed());
        assert!(events.is_empty());

        // Per-event cap across multiple data lines
        let mut event_reader = SseReader::with_limits(64, 10, 1024, 16);
        let mut events = Vec::new();
        event_reader.push(b"data: 12345\ndata: 678901\n\n", &mut events);
        assert!(event_reader.overflowed());
        assert!(events.is_empty());

        // Total stream byte cap
        let mut stream_reader = SseReader::with_limits(64, 64, 16, 16);
        let mut events = Vec::new();
        stream_reader.push(b"data: ok\n\n", &mut events);
        assert!(!stream_reader.overflowed());
        assert_eq!(events.len(), 1);
        stream_reader.push(b"data: overflow\n\n", &mut events);
        assert!(stream_reader.overflowed());

        // Event count cap
        let mut count_reader = SseReader::with_limits(64, 64, 1024, 2);
        let mut events = Vec::new();
        count_reader.push(b"data: 1\n\ndata: 2\n\ndata: 3\n\n", &mut events);
        assert!(count_reader.overflowed());
        assert_eq!(events.len(), 2);
    }
}
