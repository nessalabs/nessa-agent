use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_contract_cloud::shapes::{
    DocChanged, DocEndReason, DocEnded, DocPerson, DocPersonKind, DocPresence,
};
use nessa_docs::application::LiveEvent;
use nessa_docs::domain::ConnectionEnd;
use serde::Serialize;
use std::sync::Arc;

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

pub(super) type Signals = Box<dyn Iterator<Item = DocSignal> + Send>;

fn changed(live_id: &str, seq: u64, change: Arc<[u8]>, by: Told) -> Signals {
    let live_id = live_id.to_owned();
    let count = change.len().div_ceil(PIECE_BYTES);
    Box::new((0..count).filter_map(move |at| {
        let piece = change.chunks(PIECE_BYTES).nth(at)?;
        let changed = DocChanged {
            live_id: live_id.clone(),
            seq,
            data: STANDARD.encode(piece),
            more: (at + 1 < count).then_some(true),
            by: by.wire(),
        };
        signal(nessa_contract_cloud::events::DOCS_CHANGED, &changed)
    }))
}

pub(super) fn signals(live_id: &str, event: LiveEvent, by: Option<Told>) -> Signals {
    let one = match (event, by) {
        (LiveEvent::Changed { place, change, .. }, Some(by)) => {
            return changed(live_id, place, change, by)
        }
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
            signal(
                nessa_contract_cloud::events::DOCS_PRESENCE_CHANGED,
                &presence,
            )
        }
        (LiveEvent::Ended(reason), _) => {
            let reason = match reason {
                ConnectionEnd::AccessEnded => DocEndReason::AccessEnded,
                ConnectionEnd::Removed => DocEndReason::Removed,
                ConnectionEnd::Behind => DocEndReason::Behind,
                ConnectionEnd::Reload | ConnectionEnd::Idle => DocEndReason::Reload,
                ConnectionEnd::Left => return Box::new(std::iter::empty()),
            };
            let ended = DocEnded {
                live_id: live_id.to_owned(),
                reason,
            };
            signal(nessa_contract_cloud::events::DOCS_FOLLOW_ENDED, &ended)
        }
        (LiveEvent::Changed { .. } | LiveEvent::Presence { .. }, None) => None,
    };
    Box::new(one.into_iter())
}
