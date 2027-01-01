-- Channels (`ChannelStore`), and which conversation is in which. A channel
-- is owned by a person or a group in one organization. A file older than
-- the upgrade steps reach makes the gateway start its conversations again.
CREATE TABLE channels (
    channel TEXT PRIMARY KEY NOT NULL,
    organization_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('person', 'group')),
    owner_id TEXT NOT NULL,
    request_id TEXT NOT NULL,
    name TEXT NOT NULL,
    folder TEXT NOT NULL,
    folder_made INTEGER NOT NULL CHECK (folder_made IN (0, 1)),
    agent TEXT NOT NULL,
    model TEXT NOT NULL,
    mode TEXT NOT NULL,
    notes TEXT NOT NULL,
    -- A JSON array of absolute paths, in the order the person gave them.
    resources TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    -- Where its main agent and its threads run: `local`, `boat`, `pool`, or
    -- one computer by its place name (ChannelExecution reads them).
    coordinator_placement TEXT NOT NULL DEFAULT 'local' CHECK (length(coordinator_placement) BETWEEN 1 AND 253),
    thread_placement TEXT NOT NULL DEFAULT 'local' CHECK (length(thread_placement) BETWEEN 1 AND 253),
    -- Whether its coordinator is on; off keeps its main conversation.
    coordinator_on INTEGER NOT NULL DEFAULT 1 CHECK (coordinator_on IN (0, 1)),
    twin_of TEXT,
    -- The installed app's principal this channel is the own project of.
    made_for TEXT,
    -- Whether a thread an agent starts gets a branch of its own.
    own_branches INTEGER NOT NULL DEFAULT 1 CHECK (own_branches IN (0, 1)),
    UNIQUE (organization_id, owner_kind, owner_id, request_id)
) STRICT;
CREATE TABLE channel_conversations (
    conversation TEXT PRIMARY KEY NOT NULL,
    channel TEXT NOT NULL REFERENCES channels (channel)
) STRICT;
-- A replacement is recorded after its predecessor's conversation was erased,
-- or when the person moved the channel's main agent to another run location;
-- a moved predecessor stays in the channel as an ordinary thread.
CREATE TABLE channel_coordinator_replacements (
    retired TEXT PRIMARY KEY NOT NULL,
    channel TEXT NOT NULL REFERENCES channels (channel),
    coordinator TEXT NOT NULL UNIQUE,
    generation INTEGER NOT NULL CHECK (generation > 0),
    cause TEXT NOT NULL CHECK (cause IN ('coordinator_conversation_erased', 'coordinator_moved')),
    UNIQUE (channel, generation)
) STRICT;
-- How agents talk: a person's own choices (channel '' is their Nessa
-- level), and the style each conversation was started with.
CREATE TABLE reply_styles (
    organization_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    channel TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('coordinator', 'thread')),
    style TEXT NOT NULL CHECK (style IN ('plain', 'off', 'custom')),
    text TEXT CHECK ((style = 'custom') = (text IS NOT NULL) AND length(text) > 0 AND length(CAST(text AS BLOB)) <= 4096),
    PRIMARY KEY (organization_id, owner_id, channel, role)
) STRICT, WITHOUT ROWID;
-- How the tools beside a chat show: a person's own choices (channel '' is
-- their usual way), and whether agents may suggest tools to them.
CREATE TABLE tool_ways (
    organization_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    channel TEXT NOT NULL,
    tool TEXT NOT NULL CHECK (tool IN ('services', 'keys', 'database', 'api')),
    way TEXT NOT NULL CHECK (way IN ('helps', 'always', 'off')),
    PRIMARY KEY (organization_id, owner_id, channel, tool)
) STRICT, WITHOUT ROWID;
CREATE TABLE tool_suggesters (
    organization_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    suggests INTEGER NOT NULL CHECK (suggests IN (0, 1)),
    PRIMARY KEY (organization_id, owner_id)
) STRICT, WITHOUT ROWID;
-- The one suggestion of tools a person gets in a project.
CREATE TABLE tool_suggestions (
    organization_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    channel TEXT NOT NULL,
    view TEXT NOT NULL CHECK (length(view) = 32),
    -- A JSON array of tools, in the order the agent gave them.
    tools TEXT NOT NULL,
    stands TEXT NOT NULL CHECK (stands IN ('showing', 'open', 'added', 'not_now')),
    PRIMARY KEY (organization_id, owner_id, channel)
) STRICT, WITHOUT ROWID;
CREATE TABLE channel_step_agents (
    channel TEXT NOT NULL,
    step TEXT NOT NULL CHECK (step IN ('planning', 'plan_review', 'work', 'work_review', 'docs')),
    agent TEXT NOT NULL CHECK (length(agent) > 0),
    model TEXT NOT NULL CHECK (length(model) > 0),
    effort TEXT CHECK (effort IS NULL OR length(effort) > 0),
    PRIMARY KEY (channel, step)
) STRICT, WITHOUT ROWID;
CREATE TABLE conversation_reply_styles (
    conversation TEXT PRIMARY KEY NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('coordinator', 'thread')),
    style TEXT NOT NULL CHECK (style IN ('plain', 'off', 'custom')),
    text TEXT CHECK ((style = 'custom') = (text IS NOT NULL) AND length(text) > 0 AND length(CAST(text AS BLOB)) <= 4096),
    -- The job its role was told when it was created (a coordinator's), kept
    -- as told: a conversation from before jobs has none and is told none.
    job TEXT CHECK (job IS NULL OR (length(job) > 0 AND length(CAST(job AS BLOB)) <= 8192)),
    steps TEXT CHECK (steps IS NULL OR (length(steps) > 0 AND length(CAST(steps AS BLOB)) <= 8192)),
    effort TEXT CHECK (effort IS NULL OR length(effort) > 0),
    saved TEXT CHECK (saved IS NULL OR (length(saved) > 0 AND length(CAST(saved AS BLOB)) <= 8192))
) STRICT, WITHOUT ROWID;
CREATE TABLE change_guides (
    root TEXT PRIMARY KEY NOT NULL,
    version TEXT NOT NULL CHECK (length(version) = 64),
    guide TEXT NOT NULL,
    conversation TEXT NOT NULL
) STRICT, WITHOUT ROWID;
CREATE INDEX change_guides_by_conversation ON change_guides (conversation);
CREATE TABLE channel_places (
    organization_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('person', 'group')),
    owner_id TEXT NOT NULL,
    channel TEXT NOT NULL,
    version INTEGER NOT NULL CHECK (version >= 0),
    home_box TEXT,
    twins TEXT NOT NULL,
    PRIMARY KEY (organization_id, owner_kind, owner_id, channel)
) STRICT;
CREATE INDEX channel_places_by_home ON channel_places (home_box) WHERE home_box IS NOT NULL;
-- Each move of a channel to another owner (`owners.set`): the owner it
-- left and the one it joined, who asked, through which surface and action,
-- and when. Written with the move; never changed or removed.
CREATE TABLE channel_transfers (
    channel TEXT NOT NULL,
    organization_id TEXT NOT NULL,
    from_kind TEXT NOT NULL CHECK (from_kind IN ('person', 'group')),
    from_id TEXT NOT NULL,
    to_kind TEXT NOT NULL CHECK (to_kind IN ('person', 'group')),
    to_id TEXT NOT NULL,
    initiator_id TEXT NOT NULL,
    surface TEXT NOT NULL,
    action TEXT NOT NULL,
    at_ms INTEGER NOT NULL CHECK (at_ms >= 0)
) STRICT;
CREATE INDEX channel_transfers_by_channel ON channel_transfers (channel);
PRAGMA user_version = 18;
