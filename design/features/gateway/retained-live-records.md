# Live record delivery to an enrolled reader

An explicitly selected native record carrier lets a connected reader arm one page from its saved record position. The origin watches the selected conversation and checks the proved credential and current record permissions through the final fragment. The receiver publishes the validated page through its existing retained transcript store.

- **LIVEPAGE-001** An enrolled reader that selects live delivery on a mounted gateway reads a bounded page from its durable cursor and resumes at the committed position after reopening. Required scenarios: direct_and_relay.
- **LIVEPAGE-002** The receiver only selects live delivery with explicit peer acceptance. A chosen relay never uses a reachable direct address after refusal. Current policy decisions govern each read, including a read on a previously accepted session. Required scenarios: refused.

- **LIVEPAGE-003** On the development app's explicit live route one native call can receive two separate commits with two successive page credits on one selected connection. A subsequent open sees the last committed position. Required scenarios: selected_app.

- **LIVEPAGE-004** An opted-in grant follow keeps receiving withdrawals while its one selected record read waits. A withdrawal fences late publication and uses the existing cache purge. Required scenarios: grant_control.

- **LIVEPAGE-005** A decoded live page becomes ineligible when its grant is withdrawn before the writer applies it. The old page cannot restore purged rows. Required scenarios: withdrawn_receipt.

- **LIVEPAGE-006** An opted-in desktop follows only the exact retained scope of its focused conversation while panes are showing. The existing window publication withdraws the lease when the pane closes or the connection ends, including when the ordinary Product view stays warm. Replacing the focused conversation withdraws the prior scope, and a second view of the same scope remains eligible until that view also goes away. Required scenarios: `window_focus_tracks_replacement_and_withdrawal_on_its_own_slot` and `only_the_focused_scope_is_held_while_warm_views_survive_close`.

- **LIVEPAGE-007** A received page from an older grant revision is discarded when the same scope remains readable. The selected worker arms from current durable progress and authority. A temporary transport failure returns ownership to the ordinary reader until a new live binding is accepted. Required scenarios: `changed_grant_revision` and `transport_outage_releases_product_until_new_live_acceptance`.

- **LIVEPAGE-008** A selected live read returns replica reset, damage, quota and write failures to the ordinary retained poller. It uses the existing recovery for the reported failure and leaves ambiguous writes for the next read to reconcile. A carrier-only failure cannot leave an unreadable route owning the focused chat. A definitive denial still fences an accepted route. Required scenarios: `retained_source_head_behind_reaches_the_grant_loop`, `accepted_live_worker_forwards_replica_failures_to_the_poller` and `rejected_or_malformed_carrier_leaves_the_product_route_available`.

- **LIVEPAGE-009** Each page on an accepted live binding uses one request and reply. The origin checks current scope and record permissions during the wait and through the final fragment. The follower rechecks its current grant and durable position before committing the response. Required scenario: `withdrawn_receipt`.

- **LIVEPAGE-010** An accepted live binding outlasts the native enrollment deadline while admitted requests continue. Only successfully authorized Page operations renew its bounded I/O window. Incomplete frames, refusal and socket shutdown cannot prolong it. Required scenario: `admitted_live_record_outlasts_enrollment_without_reviving_expired_socket`.

- **LIVEPAGE-011** On an existing native peer subscription, a desktop uses LivePage only after this authenticated grant connection advertises support and the explicitly selected binding accepts its scope. An older origin may reject the new option once and the follower then uses Product on the same connection. A fresh authenticated subscription asks again. Explicit disable on either gateway keeps Product; default mounting excludes phone and paired-device credentials. Required scenarios: `grant_live_page_negotiation_falls_back_once_and_is_fresh_on_each_session` and `grant_live_page_negotiation_respects_local_disable_and_remote_refusal`.
