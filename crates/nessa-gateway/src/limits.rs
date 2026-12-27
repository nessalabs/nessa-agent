//! Every operational limit the gateway can hit, named once.
//!
//! This module states no number of its own. A count, a duration, or a byte
//! bound is read from the owner that already enforces it: the tier-3 value
//! [`OperationalLimits`], a fixed socket constant, or a bound the protocol
//! schema publishes. `docs/limits.md` is that catalogue rendered, and the
//! test beside this module refuses a copy that has drifted.
use crate::conversation::application::DISCOVERY_STEPS_PER_READ;
use crate::conversation::application::MAX_DOCUMENT_BYTES;
use crate::conversation::application::{
    MAX_ADMITTED_POLICIES, MAX_DRIVE_GRANTS_PER_CONVERSATION, MAX_SHARE_GRANTS_PER_CONVERSATION,
};
use crate::conversation::application::{MAX_AGENT_TOOL_ADMISSIONS, MAX_EVENT_READERS};
use crate::conversation::application::{
    MAX_DIRECTORY_LIST_ENTRIES, MAX_DIRECTORY_READ_BYTES, MAX_DIRECTORY_WRITE_BYTES,
    MAX_PENDING_DIRECTORY_RECORDS,
};
use crate::conversation::domain::{ToolRules, MAX_DIRECTORY_PATH_BYTES};
use crate::mcp_servers::infrastructure::{MAX_BUILT_IN_CALLS, MAX_BUILT_IN_LINE_BYTES};
use crate::product::operational_limits::EVENT_SLOTS;
use crate::product::passive_read::deadlines::RECORD_SEND_TIMEOUT;
use crate::product::{
    OperationalLimits, SessionSettings, MOST_ANSWERS_WAITING, MOST_CALLS_WAITING,
    MOST_EVENT_READERS, RECORD_LANE, RECORD_SLOT, REFUSAL_LANE,
};
use crate::providers::slot_pages::MAX_CONNECTION_PAGES;
use crate::providers::slots::MAX_PAGE_BYTES;
use nessa_agent_ports::agent_execution::sessions::{NoteRecord, NoteText};
use nessa_app_package::MAX_PAGE_RECORDS;
use nessa_attachments::application::HeldReads;
use nessa_attachments::domain::Attachment;
use nessa_contract_people::limits::MAX_SHARE_PAGE;
use nessa_contract_work::limits::{LIBRARY_PAGE_BYTES, MAX_LIBRARY_PAGE, MAX_LIBRARY_QUERY_CHARS};
use nessa_docs_core::admission::{
    CHANGE_PER_DOCUMENT, COPY_AFTER_BYTES, COPY_AFTER_CHANGES, MAX_CONNECTIONS, MAX_JOINED,
    MAX_PRESENCE_BYTES, MAX_UNREAD_BYTES, MAX_WAITING_EVENTS, STATE_PER_DOCUMENT,
};
use nessa_docs_core::edits::MAX_EDITS;
use nessa_docs_core::version_timer::VERSION_AFTER_MS;
use nessa_gateway_frame::{
    FEEDS_AT_ONCE, FEED_OPENED_WITHIN, PACKETS_WAITING, PACKET_TAKEN_WITHIN,
};
use nessa_installed_apps::record::{MAX_RECORDS, MAX_RECORD_BYTES, MAX_SHELF_BYTES};
use nessa_peer_gateways::application::DISCOVERY_WINDOW;
use nessa_peer_gateways::infrastructure::{
    AUDIT_QUEUE, POLL_BACKOFF_CAP, POLL_INTERVAL, PREEMPT, READS_AT_ONCE, READ_BUDGET,
    WITHDRAWN_PER_READ,
};
use nessa_product_values::limits::{
    FOLLOW_WRITE_MS, MAX_CONNECTION_FOLLOWS, MAX_LIVE_FEEDS_OF_ONE,
    MAX_PRODUCT_CLIENT_ID_CHARACTERS, MAX_PRODUCT_SURFACE_INSTANCE_CHARACTERS,
    MAX_RECORD_RESPONSE_BYTES,
};
use nessa_protocol::protocol::MAX_PAYLOAD_BYTES;
use std::collections::BTreeMap;
use std::time::Duration;

/// One named limit: where it is enforced, and what hitting it means.
#[cfg(test)]
struct Limit {
    id: &'static str,
    tier: &'static str,
    owner: &'static str,
    meaning: &'static str,
}

/// The catalogue, in the order the rendered document lists it.
#[cfg(test)]
fn catalogue() -> &'static [Limit] {
    &[
        Limit {
            id: "product.max_payload_bytes",
            tier: "fixed",
            owner: "protocol/product/v1.json x-frameBytes.maxPayloadBytes",
            meaning: "a request frame longer than this is refused before it is decoded",
        },
        Limit {
            id: "product.max_record_response_bytes",
            tier: "fixed",
            owner: "protocol/product/v1.json RecordPageResult bounds",
            meaning: "a record page past this is refused rather than written to the socket",
        },
        Limit {
            id: "product.max_client_id_characters",
            tier: "fixed",
            owner: "protocol/product/v1.json ProductClientMetadata.id maxLength",
            meaning: "a client id longer than this is refused at the handshake",
        },
        Limit {
            id: "product.max_surface_instance_characters",
            tier: "fixed",
            owner: "protocol/product/v1.json ProductSurface.instance maxLength",
            meaning: "a surface instance longer than this is refused at the handshake",
        },
        Limit {
            id: "server.requests",
            tier: "configured",
            owner: "config.json limits.requests",
            meaning: "an ordinary request past the gateway's admission is refused",
        },
        Limit {
            id: "server.controls",
            tier: "configured",
            owner: "config.json limits.controls",
            meaning: "a control past the gateway's admission is refused",
        },
        Limit {
            id: "server.record_reads",
            tier: "configured",
            owner: "config.json limits.recordReads",
            meaning: "a record read past the gateway's admission is refused",
        },
        Limit {
            id: "server.deletions",
            tier: "configured",
            owner: "config.json limits.deletions",
            meaning: "a deletion past the gateway's admission is refused",
        },
        Limit {
            id: "server.upload_begins",
            tier: "configured",
            owner: "config.json limits.uploadBegins",
            meaning: "an upload past the gateway's admission is refused",
        },
        Limit {
            id: "server.live_conversations",
            tier: "configured",
            owner: "config.json limits.liveConversations",
            meaning: "opening a conversation past this many open at once, each with its agent running, parks the idle one used longest ago; it is refused capacity only when none can be parked",
        },
        Limit {
            id: "server.agent_idle_seconds",
            tier: "configured",
            owner: "config.json limits.agentIdleSeconds",
            meaning: "an agent idle this many seconds, nothing queued or waiting and nobody following its conversation, is stopped; the conversation stays open and the next message starts the agent again, resuming its session. 0 never stops one",
        },
        Limit {
            id: "agent.review_wait_seconds",
            tier: "configured",
            owner: "config.json agents.reviewWaitSeconds",
            meaning: "a tool review nobody answers in this many seconds is denied and the agent goes on without the tool; a read inside the workspace is allowed after 8 seconds instead (ADR 141)",
        },
        Limit {
            id: "agent.live_threads",
            tier: "configured",
            owner: "config.json subagents.maxLiveThreads",
            meaning: "an agent's create_thread while this many of its threads are at work, or made and not yet given work, is refused thread_limit_reached; inside its turn the agent closes a thread, or waits with subscribe for a busy one to finish, then creates the next; a retry of a create_thread already made is answered, not refused. 0, the default, bounds none",
        },
        Limit {
            id: "agent.thread_machines",
            tier: "configured",
            owner: "config.json subagents.maxMachines",
            meaning: "a create_thread with where new while this many machines made for threads are not deleted yet is refused place_refused and nothing is made; closing a thread that is done deletes its machine. Stopped ones count. 0 makes none",
        },
        Limit {
            id: "agent.thread_machine_idle_seconds",
            tier: "configured",
            owner: "config.json subagents.machineIdleSeconds",
            meaning: "a machine made for a thread is stopped once the thread's files are home and it had no turn for this many seconds; the thread's next turn starts it again. After a day without a turn it is deleted",
        },
        Limit {
            id: "organization.leases",
            tier: "configured",
            owner: "config.json limits.organizationLeases",
            meaning: "a lease of an agent asked of a paired environment while this many run on this gateway's paired environments together is refused environment_busy before the environment is asked. 0, the default, bounds none",
        },
        Limit {
            id: "organization.commands",
            tier: "configured",
            owner: "config.json limits.organizationCommands",
            meaning: "a command asked of a paired environment while this many run on this gateway's paired environments together is refused environment_busy before the environment is asked. 0, the default, bounds none",
        },
        Limit {
            id: "socket.ordinary_slots",
            tier: "configured",
            owner: "config.json limits.ordinarySlots",
            meaning: "an ordinary frame past this socket's slots is refused",
        },
        Limit {
            id: "socket.control_slots",
            tier: "configured",
            owner: "config.json limits.controlSlots",
            meaning: "a control frame past this socket's slots is refused",
        },
        Limit {
            id: "socket.record_slot",
            tier: "fixed",
            owner: "product socket RECORD_SLOT",
            meaning: "a second record frame while one is in flight is refused",
        },
        Limit {
            id: "socket.app_calls",
            tier: "configured",
            owner: "config.json limits.appCallsPerSocket",
            meaning: "an app call past this socket's lane is refused",
        },
        Limit {
            id: "socket.app_mount",
            tier: "configured",
            owner: "one less than limits.appCallsPerSocket",
            meaning: "a mount that would take the lane's last slot is refused",
        },
        Limit {
            id: "socket.ordinary_lane",
            tier: "derived",
            owner: "ordinary slots plus app calls per socket plus socket.event_slots",
            meaning: "a response that does not fit the ordinary lane closes the socket",
        },
        Limit {
            id: "socket.control_lane",
            tier: "derived",
            owner: "control slots",
            meaning: "a control response that does not fit the control lane closes the socket",
        },
        Limit {
            id: "socket.record_lane",
            tier: "fixed",
            owner: "product socket RECORD_LANE",
            meaning: "a second record response while one is queued closes the socket",
        },
        Limit {
            id: "socket.refusal_lane",
            tier: "fixed",
            owner: "product socket REFUSAL_LANE",
            meaning: "a refusal waits while one is queued, and the socket reads no further frame until it is",
        },
        Limit {
            id: "socket.write_timeout",
            tier: "configured",
            owner: "config.json session.writeTimeoutMs",
            meaning: "a write that outlasts this closes the socket",
        },
        Limit {
            id: "socket.record_delivery_deadline",
            tier: "fixed",
            owner: "RECORD_SEND_TIMEOUT, the schema's passive delivery budget",
            meaning: "a record response still queued at this deadline is noted and dropped",
        },
        Limit {
            id: "socket.follow_write_deadline",
            tier: "fixed",
            owner: "protocol/product/v1.json x-followLimits.writeMs",
            meaning: "a change the writer has not taken by this ends that follow, and the client opens it again; an answer or an ending unwritten by this closes the socket",
        },
        Limit {
            id: "socket.follows",
            tier: "fixed",
            owner: "protocol/product/v1.json x-followLimits.follows",
            meaning: "a follow past this on one socket is refused, whatever it follows",
        },
        Limit {
            id: "socket.follow_answers",
            tier: "fixed",
            owner: "MOST_ANSWERS_WAITING in crates/nessa-gateway/src/product/following/connection.rs",
            meaning: "a socket that asks to follow or stop while this many answers wait to be written is closed",
        },
        Limit {
            id: "socket.program_calls",
            tier: "fixed",
            owner: "MOST_CALLS_WAITING in crates/nessa-gateway/src/product/app_session/serving.rs",
            meaning: "how many calls of a plugin's key wait on one socket behind the one that runs; one past this is refused as busy",
        },
        Limit {
            id: "socket.event_readers",
            tier: "fixed",
            owner: "MOST_EVENT_READERS in crates/nessa-gateway/src/product/following/events.rs",
            meaning: "how many follows of a chat's events one socket keeps read up at once; one past this lets its reader go when it rests and reads up again at the next event, and one that finds no room is ended with again",
        },
        Limit {
            id: "live_feed.at_once",
            tier: "fixed",
            owner: "FEEDS_AT_ONCE in crates/nessa-gateway-frame/src/feeds.rs",
            meaning: "a live feed past this many on the whole gateway, tickets that wait included, is refused busy",
        },
        Limit {
            id: "live_feed.of_one",
            tier: "fixed",
            owner: "protocol/product/v1.json x-liveFeed.feedsOfOne",
            meaning: "a live feed past this many for one sign-in is refused busy; a plugin's page opens no more than this either",
        },
        Limit {
            id: "live_feed.packets_waiting",
            tier: "fixed",
            owner: "PACKETS_WAITING in crates/nessa-gateway-frame/src/feeds.rs",
            meaning: "the source is asked for no more while this many packets wait for the reader",
        },
        Limit {
            id: "live_feed.opened_within",
            tier: "fixed",
            owner: "OPENED_WITHIN in crates/nessa-gateway-frame/src/feeds.rs",
            meaning: "a ticket not used by this is let go, and is answered not_found",
        },
        Limit {
            id: "live_feed.taken_within",
            tier: "fixed",
            owner: "TAKEN_WITHIN in crates/nessa-gateway-frame/src/feeds.rs",
            meaning: "a reader that takes none of the packets that wait by this is let go with too_slow",
        },
        Limit {
            id: "grant.log_retained",
            tier: "fixed",
            owner: "GRANT_LOG_RETAINED in crates/nessa-conversation/src/application/share_grants.rs",
            meaning: "grant-log records kept for one receiver; a resume older than the oldest of them takes a full snapshot",
        },
        Limit {
            id: "conversation.share_grants",
            tier: "fixed",
            owner: "MAX_SHARE_GRANTS_PER_CONVERSATION in crates/nessa-conversation/src/application/share_grants.rs, the schema's GrantsListResult x-maxGrants",
            meaning: "the paired parties one conversation is shared with, any role; one more grants.set is refused invalid_request. grants.list returns them a page at a time",
        },
        Limit {
            id: "conversation.share_page",
            tier: "fixed",
            owner: "MAX_SHARE_PAGE in the generated product protocol, the schema's GrantsListParams limit",
            meaning: "the grants one grants.list answer holds; a limit outside 1 through this is refused invalid_request, and a page of this many grants, each at its largest policy, fits one frame",
        },
        Limit {
            id: "artifact.library_page",
            tier: "fixed",
            owner: "MAX_LIBRARY_PAGE and DEFAULT_LIBRARY_PAGE in the generated product protocol, the schema's ArtifactsListParams limit",
            meaning: "the rows one artifacts.list page holds; a limit outside 1 through this is refused invalid_request, and an absent limit asks for the default",
        },
        Limit {
            id: "artifact.library_page_bytes",
            tier: "fixed",
            owner: "LIBRARY_PAGE_BYTES in the generated product protocol, the schema's ArtifactsListResult x-pageBytes",
            meaning: "what one artifacts.list page's rows may weigh; the page stops before its rows pass it and names the last row kept as next",
        },
        Limit {
            id: "artifact.library_query",
            tier: "fixed",
            owner: "MAX_LIBRARY_QUERY_CHARS in the generated product protocol, the schema's ArtifactsListParams query",
            meaning: "the characters of an artifacts.list name query; a longer one is refused invalid_request",
        },
        Limit {
            id: "artifact.library_apps",
            tier: "fixed",
            owner: "LIBRARY_APPS in crates/nessa-conversation/src/application/service/publishing/artifact_library.rs",
            meaning: "the apps a first artifacts.list page names as having saved an artifact; past it the page names no apps",
        },
        Limit {
            id: "artifact.library_scan",
            tier: "fixed",
            owner: "LIBRARY_SCAN_BUDGET in crates/nessa-conversation/src/application/service/publishing/artifact_library.rs",
            meaning: "the artifacts one artifacts.list page reads; a page that reaches it may be short or empty with next set",
        },
        Limit {
            id: "artifact.library_facets",
            tier: "fixed",
            owner: "LIBRARY_FACETS in crates/nessa-conversation/src/application/service/publishing/artifact_library.rs",
            meaning: "the distinct owners, chats, media types and apps of the artifacts that match the name query, readable or not, that a first artifacts.list page reads and admits to name kinds and apps; past it the page names neither",
        },
        Limit {
            id: "artifact.library_kinds_chats",
            tier: "fixed",
            owner: "LIBRARY_KINDS_CHATS in crates/nessa-conversation/src/application/service/publishing/artifact_library.rs",
            meaning: "the chats holding an artifact that matches the name query, readable or not, that a first artifacts.list page admits to name kinds and apps; past it the page names neither",
        },
        Limit {
            id: "artifact.library_kinds_artifacts",
            tier: "fixed",
            owner: "LIBRARY_KINDS_ARTIFACTS in crates/nessa-conversation/src/application/service/publishing/artifact_library.rs",
            meaning: "the artifacts of the whole gateway, whatever the name query matches, that a first artifacts.list page may read to name kinds; a gateway holding more names no kinds, so a query that matches nothing reads at most this many",
        },
        Limit {
            id: "artifact.opened_mark_forward",
            tier: "fixed",
            owner: "OPENED_MARK_FORWARD_MS in crates/nessa-conversation/src/application/service/publishing/artifact_opened.rs",
            meaning: "how far forward, in milliseconds, artifacts.markOpened must move a person's opened mark before it is written again; a sooner open, or a gateway clock behind the mark, writes nothing",
        },
        Limit {
            id: "conversation.drive_grants",
            tier: "fixed",
            owner: "MAX_DRIVE_GRANTS_PER_CONVERSATION in crates/nessa-conversation/src/application/share_grants.rs",
            meaning: "the drive grants one conversation holds; one more grants.set naming drive is refused invalid_request",
        },
        Limit {
            id: "conversation.drive_policies",
            tier: "fixed",
            owner: "MAX_ADMITTED_POLICIES in crates/nessa-conversation/src/application/drive_tools.rs",
            meaning: "the Drive grant policies one open conversation keeps for the turns it admitted, by grant and revision; past this the least recently admitted is let go, and a turn still needing it has its tool calls refused, never allowed",
        },
        Limit {
            id: "conversation.notes",
            tier: "fixed",
            owner: "NoteRecord::MAX_PER_CONVERSATION in crates/nessa-agent-ports/src/agent_execution/sessions/notes.rs",
            meaning: "the notes one conversation keeps, every author's together; one more sessions.addNote is refused note_limit_reached and nothing is saved",
        },
        Limit {
            id: "conversation.note_rate",
            tier: "fixed",
            owner: "NoteRecord::MAX_PER_AUTHOR_IN_WINDOW and RATE_WINDOW_MS in crates/nessa-agent-ports/src/agent_execution/sessions/notes.rs",
            meaning: "the notes one author, a principal under one authority, leaves in one conversation in any 60 seconds on the gateway's wall clock; one more is refused note_limit_reached, and a clock set back makes no room",
        },
        Limit {
            id: "conversation.pending_notes",
            tier: "fixed",
            owner: "NoteRecord::MAX_PENDING in crates/nessa-agent-ports/src/agent_execution/sessions/notes.rs",
            meaning: "the next_turn notes one conversation keeps waiting for a turn, not counting one past its lifetime; one more next_turn note is refused note_limit_reached and nothing is saved",
        },
        Limit {
            id: "conversation.note_lifetime",
            tier: "fixed",
            owner: "NoteRecord::PENDING_LIFETIME_MS in crates/nessa-agent-ports/src/agent_execution/sessions/notes.rs",
            meaning: "how long a next_turn note waits for a turn, from when it was accepted, on the gateway's wall clock; the first turn admitted after that retires it expired",
        },
        Limit {
            id: "conversation.notes_per_turn",
            tier: "fixed",
            owner: "UserMessage::MAX_NOTES in crates/nessa-agent-domain/src/agent_execution/prompts/value_objects/user_message.rs, which NoteRecord::MAX_PER_TURN follows",
            meaning: "the next_turn notes one turn takes, the oldest first; the rest wait for the next turn",
        },
        Limit {
            id: "conversation.note_bytes",
            tier: "fixed",
            owner: "NoteText::MAX_BYTES in crates/nessa-agent-ports/src/agent_execution/sessions/notes.rs, the schema's SessionsAddNoteParams",
            meaning: "the longest note's text, in UTF-8 bytes; a longer or all-blank one is refused invalid_request",
        },
        Limit {
            id: "conversation.tool_policy_rules",
            tier: "fixed",
            owner: "ToolRules::MAX_RULES in crates/nessa-conversation/src/domain/value_objects/share_access.rs, the schema's SessionToolPolicy",
            meaning: "the patterns each of a drive grant's allow and deny lists holds; a grants.set with more in either is refused invalid_request",
        },
        Limit {
            id: "conversation.tool_policy_rule_bytes",
            tier: "fixed",
            owner: "ToolRules::MAX_RULE_BYTES in crates/nessa-conversation/src/domain/value_objects/share_access.rs, the schema's SessionToolPolicy",
            meaning: "the longest tool policy pattern, in UTF-8 bytes; a grants.set with a longer one is refused invalid_request",
        },
        Limit {
            id: "record.read_work_budget",
            tier: "configured",
            owner: "config.json limits.readWorkBudgetMs",
            meaning: "a cold read still preparing at this budget answers that it is preparing",
        },
        Limit {
            id: "artifact.max_file_bytes",
            tier: "fixed",
            owner: "attachments Attachment::MAX_BYTES",
            meaning: "the gateway refuses to keep a larger file",
        },
        Limit {
            id: "artifact.conversation_records",
            tier: "fixed",
            owner: "nessa-artifacts-core MAX_CHAT_LINKS",
            meaning: "a conversation linking to this many artifacts makes and links no other; the write is refused output_limit_reached",
        },
        Limit {
            id: "artifacts.listVersions",
            tier: "fixed",
            owner: "nessa-artifacts-core MAX_VERSIONS, the schema's ArtifactVersion maximum",
            meaning: "a publish that would record one more version of an artifact holding this many is refused version_limit_reached and nothing is recorded",
        },
        Limit {
            id: "artifact.held_bytes",
            tier: "fixed",
            owner: "nessa-artifacts-core MAX_CHAT_BYTES",
            meaning: "a write past the bytes the artifacts made in a conversation may hold together is refused quota and nothing is recorded",
        },
        Limit {
            id: "artifact.write_receipts",
            tier: "fixed",
            owner: "nessa-artifacts MAX_RECEIPTS",
            meaning: "past this many a conversation's oldest write receipt is let go of; a retry of its request is decided again as a new write",
        },
        Limit {
            id: "artifact.edits",
            tier: "fixed",
            owner: "MAX_EDITS in crates/nessa-docs-core/src/edits.rs",
            meaning: "an edit_artifact call with more edits is refused invalid_request and nothing is recorded",
        },
        Limit {
            id: "artifact.document_bytes",
            tier: "fixed",
            owner: "nessa-conversation MAX_DOCUMENT_BYTES",
            meaning: "an edit_artifact or a publish_file replace over a document larger than this is refused too_large and nothing is recorded",
        },
        Limit {
            id: "artifact.read_range_bytes",
            tier: "fixed",
            owner: "attachments HeldReads::MAX_RANGE_BYTES, the schema's ArtifactsReadParams maxBytes",
            meaning: "the most bytes one artifacts.read answers with; its base64 fits the socket's ordinary frame",
        },
        Limit {
            id: "app.records",
            tier: "fixed",
            owner: "nessa-apps-core record::MAX_RECORDS",
            meaning: "a write that would add one more record to an app holding this many is refused record_limit_reached and nothing is stored",
        },
        Limit {
            id: "app.record_bytes",
            tier: "fixed",
            owner: "nessa-apps-core record::MAX_RECORD_BYTES, the schema's RecordsSetParams json",
            meaning: "a record's JSON longer than this is refused invalid_request and nothing is stored",
        },
        Limit {
            id: "app.records_bytes",
            tier: "fixed",
            owner: "nessa-apps-core record::MAX_SHELF_BYTES",
            meaning: "a write that would take an app's records past this together is refused record_limit_reached and nothing is stored",
        },
        Limit {
            id: "app.record_page",
            tier: "fixed",
            owner: "nessa-app-package MAX_PAGE_RECORDS, the schema's RecordsListResult records",
            meaning: "the most records one records.list answers with, fewer when their bytes fill the frame; the cursor goes on from the last",
        },
        Limit {
            id: "attachment.write_piece_bytes",
            tier: "fixed",
            owner: "attachments socket::MAX_PIECE_BYTES, the schema's AttachmentsWriteUploadParams data",
            meaning: "the most bytes one attachments.writeUpload piece carries; its base64 fits the socket's ordinary frame",
        },
        Limit {
            id: "server.socket_uploads",
            tier: "fixed",
            owner: "attachments socket::MAX_SOCKET_UPLOADS",
            meaning: "uploads attachments.writeUpload receives in pieces at once across the gateway; past this a first piece is refused busy and nothing starts",
        },
        Limit {
            id: "artifact.read_busy_wait",
            tier: "fixed",
            owner: "attachments HeldReads::BUSY_WAIT",
            meaning: "how long one artifacts.read waits, queued in arrival order, for the store's one read slot before it answers busy",
        },
        Limit {
            id: "server.artifact_reads",
            tier: "fixed",
            owner: "attachments HeldReads::CONCURRENT_READS",
            meaning: "artifacts.read requests the gateway reads or waits on at once, apart from server.requests; past this one is refused busy at once",
        },
        Limit {
            id: "server.change_reads",
            tier: "fixed",
            owner: "changes ChangesService::CONCURRENT_READS",
            meaning: "changes requests the gateway runs git for at once, apart from server.requests; past this one is refused busy at once",
        },
        Limit {
            id: "artifact.publish_deadline",
            tier: "fixed",
            owner: "conversation publish_file::PUBLISH_READ",
            meaning: "a published file not read and checked by then is refused, and nothing recorded",
        },
        Limit {
            id: "record.discovery_steps",
            tier: "fixed",
            owner: "record read DISCOVERY_STEPS_PER_READ",
            meaning:
                "a cold read that uses every discovery step answers that the source is preparing",
        },
        Limit {
            id: "peer.poll_interval",
            tier: "fixed",
            owner: "POLL_INTERVAL in crates/nessa-peer-gateways/src/infrastructure/poller.rs",
            meaning: "how often each peer is read again, jittered 80 to 120 percent; an Active peer holds grants.follow and a sessions.followView for each session its follow rule names until that peer stops or the follow ends, and that read does not call catalogueHead; a dropped follow resumes after this interval",
        },
        Limit {
            id: "peer.poll_backoff_cap",
            tier: "fixed",
            owner: "POLL_BACKOFF_CAP in crates/nessa-peer-gateways/src/infrastructure/poller.rs",
            meaning: "the longest wait a peer is scheduled for between reads, jitter included; a peer that keeps failing waits twice as long each time, from the interval up to this; a peer that is due while every read slot is taken waits for a slot on top of this",
        },
        Limit {
            id: "peer.read_budget",
            tier: "fixed",
            owner: "READ_BUDGET in crates/nessa-peer-gateways/src/infrastructure/poller.rs",
            meaning: "the longest the first pass of one peer read runs, on the injected clock, before an Active follow of grants is up; a read that reaches it having saved something ends incomplete and continues on the next cycle, and one that saved nothing is unreachable and backs off. Once that follow is up the read stays until the peer stops or the follow ends. Each peer has this timeout of its own, so a slow or failing peer is reported and the others are read without waiting it out",
        },
        Limit {
            id: "peer.preempt",
            tier: "fixed",
            owner: "PREEMPT in crates/nessa-peer-gateways/src/infrastructure/commands.rs",
            meaning: "the longest peerGateways.remove, peerGateways.setRelay, or peerGateways.setCopied waits for the read of the peer it names to give back that peer's turn; peerGateways.add does not stop a read. At least twice the read's unstoppable connect (the 5 s handshake), and the read only queues its audit records before it gives the turn back, so past it the command answers busy only if local storage stalls",
        },
        Limit {
            id: "peer.audit_queue",
            tier: "fixed",
            owner: "AUDIT_QUEUE in crates/nessa-peer-gateways/src/infrastructure/audit.rs",
            meaning: "the most peer audit records waiting to be written, one at a time in the order they were handed over; sized for every read running at once plus two owner records, and a further owner command waits for a place inside its 5 s audit deadline; a record past it is refused at once, its sequence left as a gap, so peerGateways.add, peerGateways.remove, peerGateways.setRelay, or peerGateways.setCopied answers audit_unavailable before any effect and a peer read's change stands with its record logged as not kept",
        },
        Limit {
            id: "peer.reads_at_once",
            tier: "fixed",
            owner: "READS_AT_ONCE in crates/nessa-peer-gateways/src/infrastructure/poller.rs",
            meaning: "how many peer gateways are read at once; one more stays due until a read finishes and frees a place, and is not failed or skipped. An Active follow frees its place when the first grant snapshot is stored, and holds that peer's turn until the peer stops or the follow ends",
        },
        Limit {
            id: "peer.withdrawn_per_read",
            tier: "fixed",
            owner: "WITHDRAWN_PER_READ in crates/nessa-peer-gateways/src/infrastructure/poller.rs",
            meaning: "the most conversations one read of a peer gateway withdraws, sixteen records of 64; a read that reaches it ends incomplete and the next cycle, soon, withdraws the rest",
        },
        Limit {
            id: "peer.discovery_window",
            tier: "fixed",
            owner: "DISCOVERY_WINDOW in crates/nessa-peer-gateways/src/application/discovery.rs",
            meaning: "how long one LAN announcement token is the token for its window; a paired peer also accepts the window on either side. The window index is Unix milliseconds divided by this, with integer division",
        },
        Limit {
            id: "mcp.built_in_calls",
            tier: "fixed",
            owner: "built-in MCP server MAX_BUILT_IN_CALLS",
            meaning: "a tool call past this many running on one stand-in's connection is answered with an error",
        },
        Limit {
            id: "agent_tools.waiting_reads",
            tier: "fixed",
            owner: "MAX_EVENT_READERS in crates/nessa-conversation/src/application/agent_tools.rs",
            meaning: "a `subscribe` past this many running for one source conversation is refused subscription_capacity; other sources are not counted against it",
        },
        Limit {
            id: "agent_tools.source_admissions",
            tier: "fixed",
            owner: "MAX_AGENT_TOOL_ADMISSIONS in crates/nessa-conversation/src/application/agent_tools.rs",
            meaning: "an agent tool call past this many detached admissions retained by one source conversation is refused unavailable; other sources are not counted against it",
        },
        Limit {
            id: "directory.path_bytes",
            tier: "fixed",
            owner: "MAX_DIRECTORY_PATH_BYTES in crates/nessa-conversation/src/domain/directory_grants.rs",
            meaning: "a shared folder whose canonical path is longer than this is refused invalid_request by folderGrants.set",
        },
        Limit {
            id: "directory.read_bytes",
            tier: "fixed",
            owner: "MAX_DIRECTORY_READ_BYTES in crates/nessa-conversation/src/application/service/tools/directory_tools.rs",
            meaning: "a directory_read of a file larger than this is refused too_large; smaller files are answered in pages that each fit one tool answer",
        },
        Limit {
            id: "directory.write_bytes",
            tier: "fixed",
            owner: "MAX_DIRECTORY_WRITE_BYTES in crates/nessa-conversation/src/application/service/tools/directory_tools.rs",
            meaning: "a directory_write of more content than this is refused too_large; the built-in MCP message limit is sized to carry it",
        },
        Limit {
            id: "directory.list_entries",
            tier: "fixed",
            owner: "MAX_DIRECTORY_LIST_ENTRIES in crates/nessa-conversation/src/application/service/tools/directory_tools.rs",
            meaning: "a directory_list answers at most this many entries of a folder, in pages that each fit one tool answer",
        },
        Limit {
            id: "directory.pending_records",
            tier: "fixed",
            owner: "MAX_PENDING_DIRECTORY_RECORDS in crates/nessa-conversation/src/application/directory_grants.rs",
            meaning: "decision records kept while the grant store cannot take them; past this the oldest is dropped, and every call is refused until the store takes them",
        },
        Limit {
            id: "mcp.built_in_line_bytes",
            tier: "fixed",
            owner: "built-in MCP server MAX_BUILT_IN_LINE_BYTES",
            meaning: "a message longer than this ends the stand-in's connection",
        },
        Limit {
            id: "issue_slots.connection_pages",
            tier: "fixed",
            owner: "MAX_CONNECTION_PAGES in crates/nessa-gateway/src/providers/slot_pages.rs",
            meaning: "an `issues.openSlot` past this many page instances open on one connection is refused issue_slot_limit_reached; ending one with `issues.closeSlot` makes room",
        },
        Limit {
            id: "issue_slots.page_bytes",
            tier: "fixed",
            owner: "MAX_PAGE_BYTES in crates/nessa-gateway/src/providers/slots.rs",
            meaning: "a provider's slot page larger than this is not shown, and the issue shows plain",
        },
        Limit {
            id: "live_doc.joined",
            tier: "fixed",
            owner: "MAX_JOINED in crates/nessa-docs-core/src/admission.rs",
            meaning: "a `docs.join` past this many documents open on one connection is refused live_limit_reached; `docs.leave` makes room",
        },
        Limit {
            id: "live_doc.unread_bytes",
            tier: "fixed",
            owner: "MAX_UNREAD_BYTES in crates/nessa-docs-core/src/admission.rs",
            meaning: "a `docs.join` that would leave more than this many bytes of documents unread on one connection is refused live_limit_reached; reading a document's parts makes room",
        },
        Limit {
            id: "socket.event_slots",
            tier: "fixed",
            owner: "EVENT_SLOTS in crates/nessa-gateway/src/product/operational_limits.rs",
            meaning: "this many of the events that areas tell a connection wait to be sent at once; the others wait their turn and take no room from its other requests",
        },
        Limit {
            id: "live_doc.connections",
            tier: "fixed",
            owner: "MAX_CONNECTIONS in crates/nessa-docs-core/src/admission.rs",
            meaning: "a `docs.join` past this many connections in one document is refused live_limit_reached",
        },
        Limit {
            id: "live_doc.waiting_events",
            tier: "fixed",
            owner: "MAX_WAITING_EVENTS in crates/nessa-docs-core/src/admission.rs",
            meaning: "a connection with this many of a document's events unsent is ended with `docs.followEnded` behind, and joins again",
        },
        Limit {
            id: "live_doc.presence_bytes",
            tier: "fixed",
            owner: "MAX_PRESENCE_BYTES in crates/nessa-docs-core/src/admission.rs",
            meaning: "a cursor or selection longer than this is refused too_large",
        },
        Limit {
            id: "live_doc.change_per_document",
            tier: "fixed",
            owner: "CHANGE_PER_DOCUMENT in crates/nessa-docs-core/src/admission.rs",
            meaning: "one change may weigh this many times the largest document; past it `docs.change` is refused too_large",
        },
        Limit {
            id: "live_doc.state_per_document",
            tier: "fixed",
            owner: "STATE_PER_DOCUMENT in crates/nessa-docs-core/src/admission.rs",
            meaning: "a document with its editing history may weigh this many times the largest document; past it a change is refused too_large",
        },
        Limit {
            id: "live_doc.copy_after_changes",
            tier: "fixed",
            owner: "COPY_AFTER_CHANGES in crates/nessa-docs-core/src/admission.rs",
            meaning: "a document's log with this many changes is replaced by one copy",
        },
        Limit {
            id: "live_doc.copy_after_bytes",
            tier: "fixed",
            owner: "COPY_AFTER_BYTES in crates/nessa-docs-core/src/admission.rs",
            meaning: "a document's log of this many bytes is replaced by one copy",
        },
        Limit {
            id: "live_doc.version_after",
            tier: "fixed",
            owner: "VERSION_AFTER_MS in crates/nessa-docs-core/src/version_timer.rs",
            meaning: "typing waits at most this long, in milliseconds, for a version of its own",
        },
    ]
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

fn count(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

#[derive(Clone, Copy, Debug)]
pub struct ThreadLimits {
    pub live: Option<usize>,
    pub machines: usize,
    pub machine_idle: Duration,
}

impl Default for ThreadLimits {
    fn default() -> Self {
        Self {
            live: None,
            machines: 4,
            machine_idle: Duration::from_secs(5 * 60),
        }
    }
}

/// Effective server values, keyed by limit id, in sorted order.
pub fn effective_json(
    limits: &OperationalLimits,
    session: &SessionSettings,
    review_wait: Duration,
    threads: ThreadLimits,
) -> serde_json::Value {
    let mut values = BTreeMap::new();
    let mut put = |id: &str, value: u64| {
        values.insert(id.to_owned(), serde_json::Value::from(value));
    };
    put("product.max_payload_bytes", MAX_PAYLOAD_BYTES as u64);
    put(
        "product.max_record_response_bytes",
        count(MAX_RECORD_RESPONSE_BYTES),
    );
    put(
        "product.max_client_id_characters",
        count(MAX_PRODUCT_CLIENT_ID_CHARACTERS),
    );
    put(
        "product.max_surface_instance_characters",
        count(MAX_PRODUCT_SURFACE_INSTANCE_CHARACTERS),
    );
    put("server.requests", count(limits.requests()));
    put("server.controls", count(limits.controls()));
    put("server.record_reads", count(limits.record_reads()));
    put("server.deletions", count(limits.deletions()));
    put("server.upload_begins", count(limits.upload_begins()));
    put(
        "server.live_conversations",
        count(limits.live_conversations()),
    );
    put(
        "server.agent_idle_seconds",
        limits.agent_idle().map_or(0, |idle| idle.as_secs()),
    );
    put("agent.review_wait_seconds", review_wait.as_secs());
    put("agent.live_threads", threads.live.map_or(0, count));
    put("agent.thread_machines", count(threads.machines));
    put(
        "agent.thread_machine_idle_seconds",
        threads.machine_idle.as_secs(),
    );
    put(
        "organization.leases",
        limits.organization_leases().map_or(0, count),
    );
    put(
        "organization.commands",
        limits.organization_commands().map_or(0, count),
    );
    put("socket.ordinary_slots", count(limits.ordinary_slots()));
    put("socket.control_slots", count(limits.control_slots()));
    put("socket.record_slot", count(RECORD_SLOT));
    put("socket.app_calls", count(limits.app_calls_per_socket()));
    put("socket.app_mount", count(limits.app_calls_per_mount()));
    put("socket.ordinary_lane", count(limits.ordinary_lane()));
    put("socket.control_lane", count(limits.control_lane()));
    put("socket.record_lane", count(RECORD_LANE));
    put("socket.refusal_lane", count(REFUSAL_LANE));
    put("socket.write_timeout", millis(session.write_timeout()));
    put(
        "socket.record_delivery_deadline",
        millis(RECORD_SEND_TIMEOUT),
    );
    put("socket.follow_write_deadline", FOLLOW_WRITE_MS);
    put("socket.follows", count(MAX_CONNECTION_FOLLOWS));
    put("socket.follow_answers", count(MOST_ANSWERS_WAITING));
    put("socket.program_calls", count(MOST_CALLS_WAITING));
    put("socket.event_readers", count(MOST_EVENT_READERS));
    put("live_feed.at_once", count(FEEDS_AT_ONCE));
    put("live_feed.of_one", count(MAX_LIVE_FEEDS_OF_ONE));
    put("live_feed.packets_waiting", count(PACKETS_WAITING));
    put("live_feed.opened_within", millis(FEED_OPENED_WITHIN));
    put("live_feed.taken_within", millis(PACKET_TAKEN_WITHIN));
    put(
        "grant.log_retained",
        crate::conversation::application::GRANT_LOG_RETAINED,
    );
    put(
        "conversation.share_grants",
        MAX_SHARE_GRANTS_PER_CONVERSATION.unsigned_abs(),
    );
    put("conversation.share_page", count(MAX_SHARE_PAGE));
    put("artifact.library_page", count(MAX_LIBRARY_PAGE));
    put("artifact.library_page_bytes", count(LIBRARY_PAGE_BYTES));
    put("artifact.library_query", count(MAX_LIBRARY_QUERY_CHARS));
    put(
        "artifact.library_apps",
        count(crate::conversation::application::LIBRARY_APPS),
    );
    put(
        "artifact.library_scan",
        count(crate::conversation::application::LIBRARY_SCAN_BUDGET),
    );
    put(
        "artifact.library_facets",
        count(crate::conversation::application::LIBRARY_FACETS),
    );
    put(
        "artifact.library_kinds_chats",
        count(crate::conversation::application::LIBRARY_KINDS_CHATS),
    );
    put(
        "artifact.library_kinds_artifacts",
        count(crate::conversation::application::LIBRARY_KINDS_ARTIFACTS),
    );
    put(
        "artifact.opened_mark_forward",
        crate::conversation::application::OPENED_MARK_FORWARD_MS,
    );
    put(
        "conversation.drive_grants",
        MAX_DRIVE_GRANTS_PER_CONVERSATION.unsigned_abs(),
    );
    put("conversation.drive_policies", count(MAX_ADMITTED_POLICIES));
    put(
        "conversation.notes",
        count(NoteRecord::MAX_PER_CONVERSATION),
    );
    put(
        "conversation.note_rate",
        count(NoteRecord::MAX_PER_AUTHOR_IN_WINDOW),
    );
    put("conversation.pending_notes", count(NoteRecord::MAX_PENDING));
    put(
        "conversation.note_lifetime",
        millis(Duration::from_millis(NoteRecord::PENDING_LIFETIME_MS)),
    );
    put(
        "conversation.notes_per_turn",
        count(NoteRecord::MAX_PER_TURN),
    );
    put("conversation.note_bytes", count(NoteText::MAX_BYTES));
    put(
        "conversation.tool_policy_rules",
        count(ToolRules::MAX_RULES),
    );
    put(
        "conversation.tool_policy_rule_bytes",
        count(ToolRules::MAX_RULE_BYTES),
    );
    put("record.read_work_budget", millis(limits.read_work_budget()));
    put("record.discovery_steps", count(DISCOVERY_STEPS_PER_READ));
    put("artifact.max_file_bytes", Attachment::MAX_BYTES);
    put(
        "artifact.conversation_records",
        nessa_artifacts::domain::MAX_CHAT_LINKS,
    );
    put(
        "artifacts.listVersions",
        u64::from(nessa_artifacts::domain::MAX_VERSIONS),
    );
    put(
        "artifact.held_bytes",
        nessa_artifacts::domain::MAX_CHAT_BYTES,
    );
    put(
        "artifact.write_receipts",
        nessa_artifacts::domain::MAX_RECEIPTS,
    );
    put("artifact.edits", count(MAX_EDITS));
    put("artifact.document_bytes", count(MAX_DOCUMENT_BYTES));
    put("app.records", u64::from(MAX_RECORDS));
    put("app.record_bytes", u64::from(MAX_RECORD_BYTES));
    put("app.records_bytes", MAX_SHELF_BYTES);
    put("app.record_page", count(MAX_PAGE_RECORDS));
    put(
        "artifact.read_range_bytes",
        count(HeldReads::MAX_RANGE_BYTES),
    );
    put(
        "attachment.write_piece_bytes",
        count(nessa_attachments::entrypoint::socket::MAX_PIECE_BYTES),
    );
    put(
        "server.socket_uploads",
        count(nessa_attachments::entrypoint::socket::MAX_SOCKET_UPLOADS),
    );
    put("artifact.read_busy_wait", millis(HeldReads::BUSY_WAIT));
    put("server.artifact_reads", count(HeldReads::CONCURRENT_READS));
    put(
        "server.change_reads",
        count(nessa_changes::application::ChangesService::CONCURRENT_READS),
    );
    put(
        "artifact.publish_deadline",
        millis(nessa_conversation::application::PUBLISH_READ),
    );
    put("peer.poll_interval", millis(POLL_INTERVAL));
    put("peer.poll_backoff_cap", millis(POLL_BACKOFF_CAP));
    put("peer.read_budget", millis(READ_BUDGET));
    put("peer.reads_at_once", count(READS_AT_ONCE));
    put("peer.preempt", millis(PREEMPT));
    put("peer.audit_queue", count(AUDIT_QUEUE));
    put("peer.withdrawn_per_read", count(WITHDRAWN_PER_READ));
    put("peer.discovery_window", millis(DISCOVERY_WINDOW));
    put("mcp.built_in_calls", count(MAX_BUILT_IN_CALLS));
    put("directory.path_bytes", count(MAX_DIRECTORY_PATH_BYTES));
    put("directory.read_bytes", MAX_DIRECTORY_READ_BYTES);
    put("directory.write_bytes", count(MAX_DIRECTORY_WRITE_BYTES));
    put("directory.list_entries", count(MAX_DIRECTORY_LIST_ENTRIES));
    put(
        "directory.pending_records",
        count(MAX_PENDING_DIRECTORY_RECORDS),
    );
    put("mcp.built_in_line_bytes", count(MAX_BUILT_IN_LINE_BYTES));
    put("agent_tools.waiting_reads", count(MAX_EVENT_READERS));
    put(
        "agent_tools.source_admissions",
        count(MAX_AGENT_TOOL_ADMISSIONS),
    );
    put("issue_slots.connection_pages", count(MAX_CONNECTION_PAGES));
    put("issue_slots.page_bytes", count(MAX_PAGE_BYTES));
    put("live_doc.joined", count(MAX_JOINED));
    put("live_doc.unread_bytes", count(MAX_UNREAD_BYTES));
    put("socket.event_slots", count(EVENT_SLOTS));
    put("live_doc.connections", count(MAX_CONNECTIONS));
    put("live_doc.waiting_events", count(MAX_WAITING_EVENTS));
    put("live_doc.presence_bytes", count(MAX_PRESENCE_BYTES));
    put("live_doc.change_per_document", count(CHANGE_PER_DOCUMENT));
    put("live_doc.state_per_document", count(STATE_PER_DOCUMENT));
    put("live_doc.copy_after_changes", COPY_AFTER_CHANGES);
    put("live_doc.copy_after_bytes", COPY_AFTER_BYTES);
    put("live_doc.version_after", VERSION_AFTER_MS);
    serde_json::Value::Object(values.into_iter().collect())
}

#[cfg(test)]
fn value_of(id: &str, values: &serde_json::Map<String, serde_json::Value>) -> String {
    values
        .get(id)
        .and_then(serde_json::Value::as_u64)
        .map(|value| value.to_string())
        .unwrap_or_else(|| "missing".to_owned())
}

/// How long a review other than a confined read waits for a person before
/// the deadline denies it, unless `agents.reviewWaitSeconds` says otherwise.
/// Long enough to take the phone out and answer there; the SDK's own thirty
/// seconds is for a person at the desk.
pub const REVIEW_WAIT: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// The catalogue rendered as the committed `docs/limits.md`.
#[cfg(test)]
fn render(limits: &OperationalLimits, session: &SessionSettings) -> String {
    let values = match effective_json(limits, session, REVIEW_WAIT, ThreadLimits::default()) {
        serde_json::Value::Object(values) => values,
        _ => serde_json::Map::new(),
    };
    let mut document = String::from(
        "# Operational limits\n\n\
         Each row is a limit the gateway names when a refusal or a silent close hits it. \
         The number is the owner's, read when this document is rendered; this file is compared \
         to that rendering and is not edited by hand. \
         The client's preparing retries are named here and counted only in \
         `PREPARING_ATTEMPTS` (`crates/nessa-client-core/src/read_only_sync/application/follow.rs`); \
         this document does not copy that count. \
         The client's foreground phone sends are named here and counted only in \
         `FOREGROUND_SENDS` (`crates/nessa-client-core/src/outbox/domain/decide.rs`); \
         this document does not copy that count. \
         A wire field carrying the limit id is a later schema change and is not these rows.\n\n\
         | id | tier | effective | owner | what hitting it means |\n\
         | --- | --- | --- | --- | --- |\n",
    );
    for limit in catalogue() {
        document.push_str(&format!(
            "| {} | {} | {} | {} | {} |\n",
            limit.id,
            limit.tier,
            value_of(limit.id, &values),
            limit.owner,
            limit.meaning,
        ));
    }
    document.push_str(
        "\n| client.preparing_attempts | client | the client's own | \
         `PREPARING_ATTEMPTS` in `crates/nessa-client-core/src/read_only_sync/application/follow.rs` | \
         how many times a preparing read is asked again |\n\
         | client.foreground_sends | client | the client's own | \
         `FOREGROUND_SENDS` in `crates/nessa-client-core/src/outbox/domain/decide.rs` | \
         how many times one foreground phone send is asked |\n\
         | client.grant_bytes | client | the client's own | \
         `WAITING_GRANT_BYTES` in `crates/nessa-client-core/src/read_only_sync/infrastructure/gateway/grant_follow.rs` | \
         bytes of the grants that wait until a start is whole or a record read is done; past this the connection closes and the follow comes back from the place it kept |\n",
    );
    document
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Turn CRLF into LF. A Windows checkout may do the reverse to the
    /// committed file; the rendering, and what `UPDATE_LIMITS_DOC=1` writes,
    /// stay LF.
    fn lf_newlines(text: &str) -> String {
        text.replace("\r\n", "\n")
    }

    #[test]
    fn the_rendered_catalogue_matches_the_committed_document() {
        let limits = OperationalLimits::default();
        let session = SessionSettings::default();
        let rendered = render(&limits, &session);
        assert!(
            !rendered.contains('\r'),
            "UPDATE_LIMITS_DOC writes this rendering, and it is LF"
        );
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/limits.md");
        if std::env::var_os("UPDATE_LIMITS_DOC").is_some() {
            std::fs::write(path, &rendered).expect("rewrite docs/limits.md");
        }
        let committed = std::fs::read_to_string(path).unwrap_or_default();
        assert_eq!(
            lf_newlines(&committed),
            rendered,
            "docs/limits.md drifted; regenerate with UPDATE_LIMITS_DOC=1"
        );
    }

    #[test]
    fn a_crlf_checkout_of_the_catalogue_is_not_drift() {
        let rendered = render(&OperationalLimits::default(), &SessionSettings::default());
        let checked_out = rendered.replace('\n', "\r\n");
        assert_ne!(checked_out, rendered);
        assert_eq!(lf_newlines(&checked_out), rendered);
    }

    #[test]
    fn the_client_row_names_the_constant_and_does_not_copy_its_count() {
        let rendered = render(&OperationalLimits::default(), &SessionSettings::default());
        let row = rendered
            .lines()
            .find(|line| line.contains("client.preparing_attempts"))
            .expect("client row");
        assert!(row.contains("PREPARING_ATTEMPTS"));
        assert!(row.contains("the client's own"));
        assert!(!row.contains("| 4 |"));
        let foreground = rendered
            .lines()
            .find(|line| line.contains("client.foreground_sends"))
            .expect("foreground row");
        assert!(foreground.contains("FOREGROUND_SENDS"));
        assert!(foreground.contains("the client's own"));
        assert!(!foreground.contains("| 3 |"));
    }

    #[test]
    fn effective_values_follow_the_owners() {
        let limits = OperationalLimits::default();
        let session = SessionSettings::default();
        let document = effective_json(&limits, &session, REVIEW_WAIT, ThreadLimits::default());
        let values = document.as_object().expect("object");
        assert_eq!(
            values.get("server.requests").and_then(|v| v.as_u64()),
            Some(count(limits.requests()))
        );
        assert_eq!(
            values
                .get("record.read_work_budget")
                .and_then(|v| v.as_u64()),
            Some(millis(limits.read_work_budget()))
        );
        assert_eq!(
            values.get("socket.record_slot").and_then(|v| v.as_u64()),
            Some(count(RECORD_SLOT))
        );
        for limit in catalogue() {
            assert!(
                values.contains_key(limit.id),
                "{} is in the catalogue and not in the effective values",
                limit.id
            );
        }
        let keys: Vec<_> = values.keys().cloned().collect();
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(keys, sorted);
    }
}
