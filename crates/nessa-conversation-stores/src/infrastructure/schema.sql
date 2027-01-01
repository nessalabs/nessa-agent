-- Conversation metadata. The one definition, version included (the last
-- line), which the server includes (`store.rs`).
-- See docs/adr/done/196-conversation-metadata-database.md.
--
-- Any change to what this file creates raises the version and adds the step
-- that brings the version before it forward (design/features/gateway/saved-data.md).
--
-- Columns hold stored text and numbers, and a flag is 0 or 1, the file's
-- spelling of a boolean. What a valid value is — an identity, a title's
-- length, a time a list can carry — is the domain's, and is checked when a
-- row is read back, never here.

-- The incarnation changes when a new metadata file replaces an old one.
CREATE TABLE catalogue_identity (id INTEGER PRIMARY KEY CHECK (id = 1), incarnation TEXT NOT NULL) STRICT;
INSERT INTO catalogue_identity (id, incarnation) VALUES (1, lower(hex(randomblob(16))));

-- One monotonic head per owner. An owner is a person or a group in one
-- organization.
CREATE TABLE catalogue_owners (
    organization_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('person', 'group')),
    owner_id TEXT NOT NULL,
    head INTEGER NOT NULL CHECK (head >= 0),
    PRIMARY KEY (organization_id, owner_kind, owner_id)
) STRICT;

-- Who owns a conversation, who made it, and which agent it runs on. A
-- settled model change or agent switch changes its agent and model; an
-- owner transfer changes its owner.
CREATE TABLE conversations (
    id TEXT PRIMARY KEY NOT NULL,
    organization_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('person', 'group')),
    owner_id TEXT NOT NULL,
    creator_surface TEXT NOT NULL,
    creator_id TEXT NOT NULL,
    creation_action TEXT NOT NULL,
    creation_requested_at_ms INTEGER NOT NULL,
    agent TEXT NOT NULL,
    model TEXT NOT NULL,
    approval_mode TEXT NOT NULL CHECK (approval_mode IN ('ask', 'auto', 'full')),
    creation_revision INTEGER NOT NULL CHECK (creation_revision > 0),
    change_revision INTEGER NOT NULL CHECK (change_revision >= creation_revision),
    app_namespace TEXT NOT NULL DEFAULT 'nessa',
    -- The owner it was made under, kept through every move: a creation fact
    -- like the creator, which its creation audit is reconciled against.
    creation_owner_kind TEXT NOT NULL CHECK (creation_owner_kind IN ('person', 'group')),
    creation_owner_id TEXT NOT NULL,
    made_for TEXT,
    role TEXT NOT NULL DEFAULT 'standard' CHECK (role IN ('standard', 'decision_helper')),
    -- The chat it is a side chat of, for good. No list names one.
    side_of TEXT,
    FOREIGN KEY (organization_id, owner_kind, owner_id)
        REFERENCES catalogue_owners (organization_id, owner_kind, owner_id)
) STRICT;
CREATE INDEX conversations_by_owner ON conversations (organization_id, owner_kind, owner_id);
CREATE INDEX conversations_by_made_for ON conversations (organization_id, made_for)
    WHERE made_for IS NOT NULL;
CREATE INDEX conversations_by_side_of ON conversations (side_of) WHERE side_of IS NOT NULL;
CREATE INDEX conversations_by_owner_namespace ON conversations
    (organization_id, owner_kind, owner_id, app_namespace);
CREATE INDEX conversations_catalogue ON conversations
    (organization_id, owner_kind, owner_id, creation_revision, id);
CREATE INDEX conversations_change_revision ON conversations
    (organization_id, owner_kind, owner_id, change_revision DESC);

-- One correlated approval-mode decision. The pending row fences turn
-- admission until recovery has established the authoritative committed mode.
CREATE TABLE mode_requests (
    conversation_id TEXT NOT NULL REFERENCES conversations (id),
    request_id TEXT NOT NULL,
    initiator TEXT NOT NULL,
    surface TEXT NOT NULL,
    prior_mode TEXT NOT NULL CHECK (prior_mode IN ('ask', 'auto', 'full')),
    requested_mode TEXT NOT NULL CHECK (requested_mode IN ('ask', 'auto', 'full')),
    state TEXT NOT NULL CHECK (state IN ('pending', 'applied', 'not_applied')),
    application TEXT CHECK (application IN ('deferred', 'applied', 'refused', 'uncertain')),
    requested_at_ms INTEGER NOT NULL,
    PRIMARY KEY (conversation_id, request_id)
) STRICT;
CREATE UNIQUE INDEX one_pending_mode_request ON mode_requests (conversation_id) WHERE state = 'pending';

-- One native model decision, including the approval choice the harness confirmed.
CREATE TABLE model_requests (
    conversation_id TEXT NOT NULL REFERENCES conversations (id),
    request_id TEXT NOT NULL,
    initiator TEXT NOT NULL,
    surface TEXT NOT NULL,
    agent TEXT NOT NULL,
    prior_provider TEXT NOT NULL,
    prior_context TEXT NOT NULL,
    requested_provider TEXT NOT NULL,
    requested_context TEXT NOT NULL,
    prior_model TEXT NOT NULL,
    prior_mode TEXT NOT NULL CHECK (prior_mode IN ('ask','auto','full')),
    requested_model TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('pending','applied','not_applied','handed_off')),
    application TEXT CHECK (application IN ('applied','refused','uncertain')),
    failure_cause TEXT CHECK (failure_cause IN ('live_change_unsupported','provider_declined','provider_answer','audit','unstarted_work','invalid_configuration','other_context','tools_unsupported','persistence','interrupted')),
    terminal_failure_code TEXT CHECK (terminal_failure_code IS NULL OR state = 'not_applied'),
    recovery TEXT CHECK (recovery IN ('prior_verified','requested_committed')),
    applied_mode TEXT CHECK (applied_mode IN ('ask','auto','full')),
    effect TEXT CHECK (effect IN ('subsequent_responses','next_turn')),
    requested_at_ms INTEGER NOT NULL,
    PRIMARY KEY (conversation_id,request_id),
    CHECK ((application = 'applied' AND applied_mode IS NOT NULL AND effect IS NOT NULL)
        OR (application IS NULL AND applied_mode IS NULL AND effect IS NULL)
        OR (application IN ('refused','uncertain') AND applied_mode IS NULL AND effect IS NULL)),
    CHECK (prior_model <> requested_model),
    CHECK ((failure_cause IS NOT NULL) = (coalesce(application, '') IN ('refused','uncertain'))),
    CHECK (recovery IS NULL OR (recovery='prior_verified' AND application IS 'refused')
        OR (recovery='requested_committed' AND application IS 'applied')),
    CHECK (state <> 'handed_off' OR application IS 'refused'),
    CHECK (state <> 'applied' OR application = 'applied'),
    CHECK (state <> 'not_applied' OR application = 'refused'),
    CHECK (state = 'pending' OR application IS NOT NULL)
) STRICT;
CREATE UNIQUE INDEX one_pending_model_request ON model_requests(conversation_id) WHERE state='pending';

-- One admitted switch to another agent. The pending row names the agent the
-- next opening runs; the SDK history's handoff record decides whether it
-- happened, and settling commits the agent and model with the row's state.
CREATE TABLE agent_switches (
    conversation_id TEXT NOT NULL REFERENCES conversations (id),
    request_id TEXT NOT NULL,
    initiator TEXT NOT NULL,
    surface TEXT NOT NULL,
    origin TEXT NOT NULL CHECK (origin IN ('switch_agent','set_model_direct','set_model_fallback')),
    prior_mode TEXT NOT NULL CHECK (prior_mode IN ('ask','auto','full')),
    target_mode TEXT NOT NULL CHECK (target_mode IN ('ask','auto','full')),
    failure_code TEXT CHECK (state <> 'applied' OR failure_code IS NULL),
    prior_agent TEXT NOT NULL,
    prior_provider TEXT NOT NULL,
    prior_context TEXT NOT NULL,
    catalog_provider TEXT NOT NULL,
    catalog_context TEXT NOT NULL,
    requested_provider TEXT,
    requested_context TEXT,
    prior_model TEXT NOT NULL,
    requested_agent TEXT NOT NULL,
    requested_model TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('pending','applied','not_applied')),
    requested_at_ms INTEGER NOT NULL,
    PRIMARY KEY (conversation_id, request_id),
    CHECK (target_mode = prior_mode OR target_mode = 'ask'),
    CHECK ((origin = 'switch_agent' AND prior_agent <> requested_agent)
        OR (origin <> 'switch_agent' AND prior_agent = requested_agent AND prior_model <> requested_model))
) STRICT;
CREATE UNIQUE INDEX one_pending_agent_switch ON agent_switches (conversation_id) WHERE state = 'pending';

-- A deleted conversation's tombstone. Written at the fence and carried
-- further until `erased`; never removed.
CREATE TABLE deletions (
    conversation_id TEXT PRIMARY KEY NOT NULL REFERENCES conversations (id),
    organization TEXT NOT NULL,
    initiator TEXT NOT NULL,
    surface TEXT NOT NULL,
    request TEXT NOT NULL,
    requested_at_ms INTEGER NOT NULL,
    with_artifacts INTEGER NOT NULL CHECK (with_artifacts IN (0, 1)),
    -- unread | absent | recorded | unknown; `provider_session_id` only with
    -- recorded.
    provider_session TEXT NOT NULL,
    provider_session_id TEXT,
    -- NULL until the agent's own record of the session is settled.
    provider_erasure TEXT,
    erased INTEGER NOT NULL CHECK (erased IN (0, 1))
) STRICT;
CREATE INDEX unfinished_deletions ON deletions (conversation_id) WHERE erased = 0;

-- What a list shows about a conversation. Replaced on every change; removed
-- when the conversation's deletion erases it.
-- `ask` is the question an agent asked the owner (`ask_owner`) and is
-- waiting on, as JSON: a later ask replaces it, and the owner's next message,
-- which is the answer, takes it down in the write that records that message
-- (docs/design/agent-thread-tools.md).
CREATE TABLE summaries (
    conversation_id TEXT PRIMARY KEY NOT NULL REFERENCES conversations (id),
    title TEXT,
    preview TEXT,
    updated_at_ms INTEGER NOT NULL,
    archived INTEGER NOT NULL CHECK (archived IN (0, 1)),
    ask TEXT CHECK (ask IS NULL OR length(CAST(ask AS BLOB)) BETWEEN 2 AND 8192)
) STRICT;

-- Each conversation that may have a turn a restart would leave unfinished:
-- written before its agent is given a turn, removed once its agent has
-- nothing left to do. The startup sweep opens these and resumes what their
-- history says is owed; the history, not this table, decides what that is.
-- After a failure, `failures` counts the retries in a row and
-- `retry_at_ms` (Unix milliseconds) is when the next one is due.
CREATE TABLE unfinished_turns (
    conversation_id TEXT PRIMARY KEY NOT NULL REFERENCES conversations (id),
    failures INTEGER NOT NULL DEFAULT 0 CHECK (failures >= 0),
    retry_at_ms INTEGER CHECK (retry_at_ms >= 0)
) STRICT, WITHOUT ROWID;

-- Each conversation whose agent closed its thread (`close_thread`): its
-- agent is parked once idle, watched or not, whichever opening it is, until
-- a new message opens the thread again and removes the row
-- (docs/design/agent-parking.md).
CREATE TABLE closed_threads (
    conversation_id TEXT PRIMARY KEY NOT NULL REFERENCES conversations (id)
) STRICT, WITHOUT ROWID;

-- What became of every question an agent asked the owner (`ask_owner`):
-- one row per ask, written by the summary write that asks it and settled by
-- the one that takes it down, answered or replaced
-- (docs/design/agent-thread-tools.md, "Decisions"). `ask` is the ask's JSON,
-- `outcome` the JSON of how it stopped waiting, or NULL while it waits;
-- `auto_pick_paused_at_ms` when the owner paused its auto-pick, or NULL.
-- Read newest first by rowid, the order the asks were written in, never by
-- `asked_at_ms`: the wall clock can step back. Every row is kept until its
-- conversation is deleted. `answer_attempt` is the answer a writer bound
-- through `decision.settle`, with who that writer is, until it settles.
-- The outcome bound is MAX_DECISION_OUTCOME_JSON_BYTES (nessa-protocol view.rs).
CREATE TABLE owner_decisions (
    conversation_id TEXT NOT NULL REFERENCES conversations (id),
    ask_id TEXT NOT NULL,
    organization_id TEXT NOT NULL DEFAULT '',
    project_id TEXT NOT NULL DEFAULT 'default',
    asked_of TEXT,
    asked_at_ms INTEGER NOT NULL,
    shown_at_ms INTEGER CHECK (shown_at_ms IS NULL OR shown_at_ms >= 0),
    ask TEXT NOT NULL CHECK (length(CAST(ask AS BLOB)) BETWEEN 2 AND 8192),
    outcome TEXT CHECK (outcome IS NULL OR length(CAST(outcome AS BLOB)) BETWEEN 2 AND 8192),
    settled_by_principal TEXT,
    settled_at_ms INTEGER CHECK (settled_at_ms IS NULL OR settled_at_ms >= 0),
    reason TEXT CHECK (reason IS NULL OR length(CAST(reason AS BLOB)) BETWEEN 1 AND 1024),
    explained_at_ms INTEGER CHECK (explained_at_ms IS NULL OR explained_at_ms >= 0),
    changes_json TEXT NOT NULL DEFAULT '[]',
    prediction_json TEXT,
    answer_attempt TEXT,
    auto_pick_paused_at_ms INTEGER CHECK (auto_pick_paused_at_ms IS NULL OR auto_pick_paused_at_ms >= 0),
    call_pause_ended_at_ms INTEGER CHECK (call_pause_ended_at_ms IS NULL OR call_pause_ended_at_ms >= 0),
    screening_deadline_ms INTEGER CHECK (screening_deadline_ms IS NULL OR screening_deadline_ms >= 0),
    screening_stakes TEXT CHECK (screening_stakes IS NULL OR screening_stakes IN ('low', 'medium', 'high')),
    screening_why_you TEXT CHECK (screening_why_you IS NULL OR length(CAST(screening_why_you AS BLOB)) <= 160),
    screening_note TEXT CHECK (screening_note IS NULL OR length(CAST(screening_note AS BLOB)) <= 240),
    surface_cause TEXT CHECK (surface_cause IS NULL OR surface_cause IN ('verdict', 'timeout', 'helper_off', 'turn_ended', 'dispatch_failed')),
    reopened_ask_id TEXT,
    reopened_by TEXT,
    reopened_at_ms INTEGER CHECK (reopened_at_ms IS NULL OR reopened_at_ms >= 0),
    learn_closed_at_ms INTEGER CHECK (learn_closed_at_ms IS NULL OR learn_closed_at_ms >= 0),
    reason_closed_at_ms INTEGER CHECK (reason_closed_at_ms IS NULL OR reason_closed_at_ms >= 0),
    CHECK ((reopened_ask_id IS NULL) = (reopened_by IS NULL) AND (reopened_ask_id IS NULL) = (reopened_at_ms IS NULL)),
    PRIMARY KEY (conversation_id, ask_id)
) STRICT;
CREATE TABLE decision_follow_ups (
    conversation_id TEXT NOT NULL REFERENCES conversations (id),
    execution TEXT NOT NULL,
    ask_id TEXT NOT NULL,
    PRIMARY KEY (conversation_id, execution, ask_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX owner_decisions_by_ask ON owner_decisions (ask_id);
CREATE INDEX owner_decisions_project_log ON owner_decisions (organization_id, asked_of, project_id);
CREATE INDEX owner_decisions_screening_due ON owner_decisions (screening_deadline_ms)
    WHERE shown_at_ms IS NULL AND outcome IS NULL AND screening_deadline_ms IS NOT NULL;
CREATE INDEX owner_decisions_learn_owed ON owner_decisions (settled_at_ms)
    WHERE outcome IS NOT NULL AND learn_closed_at_ms IS NULL;
CREATE INDEX owner_decisions_reason_owed ON owner_decisions (explained_at_ms)
    WHERE reason IS NOT NULL AND reason_closed_at_ms IS NULL;

-- Each move of a conversation to another owner (`owners.set`): the
-- owner it left and the one it joined, who asked, through which surface and
-- action, when, and the head the move gave the owner it left. The departure
-- is a change of that owner's catalogue like any other, so its head is the
-- latest of its conversations' revisions and its departures. Rows outlive
-- their conversation, like the conversation rows themselves.
CREATE TABLE owner_transfers (
    conversation_id TEXT NOT NULL,
    organization_id TEXT NOT NULL,
    from_kind TEXT NOT NULL CHECK (from_kind IN ('person', 'group')),
    from_id TEXT NOT NULL,
    to_kind TEXT NOT NULL CHECK (to_kind IN ('person', 'group')),
    to_id TEXT NOT NULL,
    initiator_id TEXT NOT NULL,
    surface TEXT NOT NULL,
    action TEXT NOT NULL,
    at_ms INTEGER NOT NULL CHECK (at_ms >= 0),
    departure_revision INTEGER NOT NULL CHECK (departure_revision > 0),
    PRIMARY KEY (organization_id, from_kind, from_id, departure_revision)
) STRICT, WITHOUT ROWID;

CREATE TABLE project_rules (
    organization_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    owner_scope TEXT NOT NULL DEFAULT '',
    rule_id TEXT NOT NULL,
    text TEXT NOT NULL CHECK (length(text) > 0 AND length(CAST(text AS BLOB)) <= 240),
    state TEXT NOT NULL CHECK (state IN ('confirmed', 'retired', 'declined')),
    revision INTEGER NOT NULL CHECK (revision >= 1),
    source_kind TEXT NOT NULL CHECK (source_kind IN ('vision_doc', 'decision_ask', 'confirmed_assumption', 'rule_question', 'helper_note', 'manual')),
    source_json TEXT NOT NULL CHECK (length(CAST(source_json AS BLOB)) BETWEEN 2 AND 2048),
    topic_key TEXT,
    created_by TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL CHECK (created_at_ms >= 0),
    updated_by TEXT NOT NULL,
    updated_at_ms INTEGER NOT NULL CHECK (updated_at_ms >= 0),
    PRIMARY KEY (organization_id, project_id, owner_scope, rule_id)
) STRICT;
CREATE INDEX project_rules_by_state ON project_rules (organization_id, project_id, owner_scope, state);
CREATE INDEX project_rules_by_topic ON project_rules (organization_id, project_id, owner_scope, topic_key) WHERE topic_key IS NOT NULL;

CREATE TABLE project_rule_history (
    organization_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    owner_scope TEXT NOT NULL DEFAULT '',
    rule_id TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision >= 1),
    action TEXT NOT NULL CHECK (action IN ('confirm', 'edit', 'retire', 'decline')),
    actor_id TEXT NOT NULL,
    text TEXT NOT NULL CHECK (length(text) > 0 AND length(CAST(text AS BLOB)) <= 240),
    at_ms INTEGER NOT NULL CHECK (at_ms >= 0),
    PRIMARY KEY (organization_id, project_id, owner_scope, rule_id, revision),
    FOREIGN KEY (organization_id, project_id, owner_scope, rule_id)
        REFERENCES project_rules (organization_id, project_id, owner_scope, rule_id)
) STRICT;

CREATE TABLE project_rule_proposals (
    organization_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    owner_scope TEXT NOT NULL DEFAULT '',
    proposal_id TEXT NOT NULL,
    rule_id TEXT,
    base_rev INTEGER NOT NULL CHECK (base_rev >= 0),
    proposed_text TEXT NOT NULL CHECK (length(proposed_text) > 0 AND length(CAST(proposed_text AS BLOB)) <= 240),
    proposer TEXT NOT NULL,
    source_kind TEXT NOT NULL CHECK (source_kind IN ('vision_doc', 'decision_ask', 'confirmed_assumption', 'rule_question', 'helper_note', 'manual')),
    source_json TEXT NOT NULL CHECK (length(CAST(source_json AS BLOB)) BETWEEN 2 AND 2048),
    state TEXT NOT NULL CHECK (state IN ('open', 'accepted', 'rejected')),
    created_at_ms INTEGER NOT NULL CHECK (created_at_ms >= 0),
    resolved_by TEXT,
    resolved_at_ms INTEGER CHECK (resolved_at_ms IS NULL OR resolved_at_ms >= 0),
    PRIMARY KEY (organization_id, project_id, owner_scope, proposal_id),
    CHECK ((rule_id IS NULL AND base_rev = 0) OR (rule_id IS NOT NULL AND base_rev >= 1)),
    CHECK ((state = 'open' AND resolved_by IS NULL AND resolved_at_ms IS NULL)
        OR (state <> 'open' AND resolved_by IS NOT NULL AND resolved_at_ms IS NOT NULL))
) STRICT;
CREATE INDEX project_rule_proposals_open
    ON project_rule_proposals (organization_id, project_id, owner_scope, created_at_ms)
    WHERE state = 'open';

CREATE TABLE project_rule_questions (
    organization_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    owner_scope TEXT NOT NULL DEFAULT '',
    ask_id TEXT NOT NULL,
    conversation_id TEXT NOT NULL REFERENCES conversations (id),
    source_ask_id TEXT NOT NULL,
    topic_key TEXT NOT NULL,
    rule_id TEXT,
    base_rev INTEGER CHECK (base_rev IS NULL OR base_rev >= 1),
    rule_text TEXT NOT NULL CHECK (length(rule_text) > 0 AND length(CAST(rule_text AS BLOB)) <= 240),
    question TEXT NOT NULL CHECK (length(question) > 0 AND length(CAST(question AS BLOB)) <= 240),
    state TEXT NOT NULL CHECK (state IN ('open', 'confirmed', 'declined', 'withdrawn')),
    created_at_ms INTEGER NOT NULL CHECK (created_at_ms >= 0),
    resolved_at_ms INTEGER CHECK (resolved_at_ms IS NULL OR resolved_at_ms >= 0),
    PRIMARY KEY (organization_id, project_id, owner_scope, ask_id),
    UNIQUE (organization_id, project_id, owner_scope, source_ask_id),
    CHECK (base_rev IS NULL OR rule_id IS NOT NULL)
) STRICT;
CREATE UNIQUE INDEX one_open_rule_question_per_project
    ON project_rule_questions (organization_id, project_id, owner_scope)
    WHERE state = 'open';

CREATE TABLE helper_settings (
    organization_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    rev INTEGER NOT NULL DEFAULT 1 CHECK (rev >= 1),
    screen INTEGER NOT NULL DEFAULT 1 CHECK (screen IN (0, 1)),
    send_back INTEGER NOT NULL DEFAULT 0 CHECK (send_back IN (0, 1)),
    easy_choices TEXT NOT NULL DEFAULT 'wait' CHECK (easy_choices IN ('you', 'wait', 'helper')),
    easy_after_seconds INTEGER NOT NULL DEFAULT 300 CHECK (easy_after_seconds BETWEEN 60 AND 86400),
    ask_why INTEGER NOT NULL DEFAULT 1 CHECK (ask_why IN (0, 1)),
    rule_questions INTEGER NOT NULL DEFAULT 1 CHECK (rule_questions IN (0, 1)),
    agent TEXT CHECK (agent IS NULL OR (length(agent) > 0 AND length(CAST(agent AS BLOB)) <= 64)),
    model TEXT CHECK (model IS NULL OR (length(model) > 0 AND length(CAST(model AS BLOB)) <= 128)),
    PRIMARY KEY (organization_id, owner_id, project_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE channel_helpers (
    organization_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    conversation_id TEXT NOT NULL UNIQUE REFERENCES conversations (id),
    created_at_ms INTEGER NOT NULL CHECK (created_at_ms >= 0),
    PRIMARY KEY (organization_id, project_id, owner_id)
) STRICT;
CREATE INDEX channel_helpers_by_conversation ON channel_helpers (conversation_id);

CREATE TABLE helper_notes (
    organization_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    note_id TEXT NOT NULL,
    text TEXT NOT NULL CHECK (length(text) > 0 AND length(CAST(text AS BLOB)) <= 240),
    source TEXT NOT NULL CHECK (length(source) > 0 AND length(CAST(source AS BLOB)) <= 128),
    topic_key TEXT,
    rule_id TEXT,
    rule_rev INTEGER CHECK (rule_rev IS NULL OR rule_rev >= 1),
    source_ask_id TEXT,
    created_at_ms INTEGER NOT NULL CHECK (created_at_ms >= 0),
    updated_at_ms INTEGER NOT NULL CHECK (updated_at_ms >= 0),
    PRIMARY KEY (organization_id, project_id, owner_id, note_id)
) STRICT;
CREATE INDEX helper_notes_by_topic ON helper_notes (organization_id, project_id, owner_id, topic_key)
    WHERE topic_key IS NOT NULL;
CREATE INDEX helper_notes_by_owner_note ON helper_notes (organization_id, owner_id, note_id);

CREATE TABLE conversation_steers (
    steer_id TEXT PRIMARY KEY NOT NULL,
    org_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    conversation_id TEXT NOT NULL,
    chat_title TEXT NOT NULL,
    turn_id TEXT NOT NULL,
    turn_number INTEGER NOT NULL CHECK (turn_number >= 0),
    kind TEXT NOT NULL CHECK (kind IN ('steered', 'stopped', 'refused', 'other_answer', 'changed_plan', 'undone')),
    origin_kind TEXT NOT NULL CHECK (origin_kind IN ('person', 'grant', 'agent', 'workflow', 'event', 'decision_helper', 'auto_pick', 'app', 'plugin', 'nudge', 'internal')),
    origin_detail TEXT,
    words TEXT,
    before_text TEXT NOT NULL,
    target_text TEXT,
    after_text TEXT,
    at_ms INTEGER NOT NULL CHECK (at_ms >= 0),
    sent_at_ms INTEGER CHECK (sent_at_ms IS NULL OR sent_at_ms >= 0),
    evaluated_at_ms INTEGER CHECK (evaluated_at_ms IS NULL OR evaluated_at_ms >= 0)
) STRICT;
CREATE INDEX conversation_steers_by_owner
    ON conversation_steers (org_id, owner_id, at_ms DESC, steer_id DESC);
CREATE INDEX conversation_steers_by_project
    ON conversation_steers (org_id, project_id, at_ms DESC, steer_id DESC);
CREATE INDEX conversation_steers_by_conversation
    ON conversation_steers (conversation_id, at_ms DESC, steer_id DESC);

CREATE TABLE steer_send_requests (
    request_id TEXT NOT NULL,
    org_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    started_conversation_id TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL CHECK (created_at_ms >= 0),
    PRIMARY KEY (org_id, owner_id, request_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE project_rule_uses (
    use_id TEXT PRIMARY KEY NOT NULL,
    org_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    conversation_id TEXT NOT NULL,
    turn_number INTEGER NOT NULL CHECK (turn_number >= 0),
    turn_id TEXT NOT NULL,
    tool_call_id TEXT,
    rule_id TEXT NOT NULL,
    rule_rev INTEGER NOT NULL CHECK (rule_rev >= 1),
    state TEXT NOT NULL CHECK (state IN ('followed', 'corrected')),
    source TEXT NOT NULL CHECK (source IN ('turn', 'ask_owner', 'helper', 'steer')),
    note TEXT NOT NULL,
    at_ms INTEGER NOT NULL CHECK (at_ms >= 0)
) STRICT;
CREATE INDEX project_rule_uses_by_conversation
    ON project_rule_uses (conversation_id, rule_id, at_ms ASC);
CREATE INDEX project_rule_uses_by_project_rule
    ON project_rule_uses (org_id, project_id, rule_id);

PRAGMA user_version = 29;
