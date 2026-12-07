# Live record delivery to an enrolled reader

An explicitly selected native record carrier lets a connected reader arm one page from its saved record position. The origin watches the selected conversation and checks the proved credential and current record permissions through the final fragment. The receiver publishes the validated page through its existing retained transcript store.

- **LIVEPAGE-001** An enrolled reader that selects live delivery on a mounted gateway reads a bounded page from its durable cursor and resumes at the committed position after reopening. Required scenarios: direct_and_relay.
- **LIVEPAGE-002** The receiver only selects live delivery with explicit peer acceptance. A chosen relay never uses a reachable direct address after refusal. Current policy decisions govern each read, including a read on a previously accepted session. Required scenarios: refused.

- **LIVEPAGE-003** On the development app's explicit live route one native call can receive two separate commits with two successive page credits on one selected connection. A subsequent open sees the last committed position. Required scenarios: selected_app.

- **LIVEPAGE-004** An opted-in grant follow keeps receiving withdrawals while its one selected record read waits. A withdrawal fences late publication and uses the existing cache purge. Required scenarios: grant_control.

- **LIVEPAGE-005** A decoded live page becomes ineligible when its grant is withdrawn before the writer applies it. The old page cannot restore purged rows. Required scenarios: withdrawn_receipt.
