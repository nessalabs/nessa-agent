use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_docs::application::LiveEvent;
use nessa_docs::domain::ConnectionEnd;
use nessa_protocol::product::generated::{
    product_event, DocChanged, DocEndReason, DocEnded, DocPerson, DocPersonKind, DocPresence,
};
use serde::Serialize;

pub const PIECE_BYTES: usize = 32 * 1024;

#[derive(Debug)]
pub struct DocSignal {
    pub name: &'static str,
    pub payload: serde_json::Value,
}

#[derive(Clone)]
pub(super) struct Told {
    pub(super) kind: DocPersonKind,
    pub(super) name: String,
    pub(super) person: String,
}

impl Told {
    fn wire(&self) -> DocPerson {
        DocPerson {
            kind: self.kind,
            name: self.name.clone(),
            person: Some(self.person.clone()),
        }
    }
}

fn signal(name: &'static str, payload: &impl Serialize) -> Option<DocSignal> {
    let payload = serde_json::to_value(payload).ok()?;
    Some(DocSignal { name, payload })
}

fn changed(live_id: &str, seq: u64, change: &[u8], by: &Told) -> Vec<DocSignal> {
    let count = change.len().div_ceil(PIECE_BYTES);
    let pieces = change.chunks(PIECE_BYTES).enumerate();
    let pieces = pieces.filter_map(|(at, piece)| {
        let changed = DocChanged {
            live_id: live_id.to_owned(),
            seq,
            data: STANDARD.encode(piece),
            more: (at + 1 < count).then_some(true),
            by: by.wire(),
        };
        signal(product_event::DOC_CHANGED, &changed)
    });
    pieces.collect()
}

pub(super) fn signals(live_id: &str, event: LiveEvent, by: Option<&Told>) -> Vec<DocSignal> {
    match (event, by) {
        (LiveEvent::Changed { seq, change, .. }, Some(by)) => changed(live_id, seq, &change, by),
        (
            LiveEvent::Presence {
                writer, here, data, ..
            },
            Some(by),
        ) => {
            let presence = DocPresence {
                live_id: live_id.to_owned(),
                writer_id: writer.get().into(),
                by: by.wire(),
                here,
                data: data.map(|data| STANDARD.encode(data)),
            };
            Vec::from_iter(signal(product_event::DOC_PRESENCE, &presence))
        }
        (LiveEvent::Ended(reason), _) => {
            let reason = match reason {
                ConnectionEnd::AccessEnded => DocEndReason::AccessEnded,
                ConnectionEnd::Removed => DocEndReason::Removed,
                ConnectionEnd::Behind => DocEndReason::Behind,
                ConnectionEnd::Reload => DocEndReason::Reload,
                ConnectionEnd::Left => return Vec::new(),
            };
            let ended = DocEnded {
                live_id: live_id.to_owned(),
                reason,
            };
            Vec::from_iter(signal(product_event::DOC_ENDED, &ended))
        }
        (LiveEvent::Changed { .. } | LiveEvent::Presence { .. }, None) => Vec::new(),
    }
}
