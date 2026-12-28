CREATE TEMP TABLE code_names (old TEXT PRIMARY KEY, name TEXT NOT NULL);
INSERT INTO code_names VALUES
    ('temporarily_unavailable', 'busy'),
    ('forbidden', 'not_allowed'),
    ('unauthorized', 'not_signed_in'),
    ('app_limit_reached', 'plugin_limit_reached'),
    ('approval_request_conflict', 'request_reused'),
    ('attachment_capacity', 'attachment_limit_reached'),
    ('attachment_storage_unavailable', 'unavailable'),
    ('channel_not_found', 'project_not_found'),
    ('conversation_capacity', 'session_limit_reached'),
    ('conversation_closed', 'session_closed'),
    ('conversation_configuration_changed', 'session_setup_changed'),
    ('conversation_deleted', 'session_deleted'),
    ('conversation_erasure_incomplete', 'session_erase_incomplete'),
    ('conversation_not_found', 'session_not_found'),
    ('conversation_state_unreadable', 'session_unreadable'),
    ('conversation_storage_unavailable', 'unavailable'),
    ('conversations_not_configured', 'not_supported'),
    ('idempotency_conflict', 'request_reused'),
    ('mcp_session_unavailable', 'mcp_server_unavailable'),
    ('message_quota_exceeded', 'note_limit_reached'),
    ('method_unavailable', 'not_supported'),
    ('outputs_full', 'output_limit_reached'),
    ('quota', 'artifact_limit_reached'),
    ('rule_stale', 'revision_moved'),
    ('share_grant_changed', 'revision_moved'),
    ('share_target_not_paired', 'device_not_paired'),
    ('stale_rule_basis', 'rule_basis_moved'),
    ('stale_version', 'revision_moved'),
    ('submission_conflict', 'request_reused'),
    ('unknown_method', 'not_supported'),
    ('version_cap', 'version_limit_reached');

UPDATE phone_intent SET failure = (SELECT name FROM code_names WHERE old = failure)
    WHERE failure IN (SELECT old FROM code_names);
UPDATE phone_intent_event SET failure = (SELECT name FROM code_names WHERE old = failure)
    WHERE failure IN (SELECT old FROM code_names);

DROP TABLE code_names;
PRAGMA user_version = 2;
