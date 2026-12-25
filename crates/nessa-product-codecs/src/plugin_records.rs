use nessa_app_package::{AppRecord, RecordWriter};
use nessa_contract_work::shapes::PluginRecord;

pub fn shown(record: AppRecord) -> PluginRecord {
    PluginRecord {
        key: record.key,
        json: record.json,
        revision: record.revision,
        session_id: match record.writer {
            RecordWriter::App => None,
            RecordWriter::Agent { chat } => Some(chat),
        },
    }
}
