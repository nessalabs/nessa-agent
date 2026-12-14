# Issue and review providers

## User intent

A team can configure its own tracker and review service and use the same board,
review, permission and audit surfaces as GitHub. Its provider authenticates on
the machine where it runs. Material classified local-only stays on that machine.

## Requirements

- **PROVIDER-001**: A supervised adapter opens without handing credentials to the gateway. Its declared operations limit what people and agents can request. Cedar authorizes the principal, action and resource at execution and at delivery.
  Required scenarios: read-only, policy-denial, provider-restart
- **PROVIDER-002**: A host identity survives explicit moves across scopes. Address reuse creates a distinct object. A changed-since page and checkpoint commit together. Concurrent writers use expected versions and durable mutation receipts.
  Required scenarios: opaque-page, moved-and-reused, crash-mid-page, duplicate-delivery, concurrent-edits, throttled
- **PROVIDER-003**: Local-only inputs and derivatives reach only authenticated same-machine consumers. Loss of authority hides projections and invalidates queued deliveries, searches, aliases, links and receipts. Audit captures outcomes without provider text.
  Required scenarios: export, remote-device, derived-link, revoke-during-sync, revoked-restart
- **PROVIDER-004**: Issues preserve provider workflow fields and link to reviews, conversations and local changes. Reviewers can inspect ordered revisions across repos or uploaded snapshots, discuss anchored lines and submit verdicts.
  Required scenarios: custom-state-round-trip, multi-issue-review, outdated-thread, snapshot-diff
- **PROVIDER-005**: Existing GitHub connections, board items and links survive a retryable migration. An adapter qualifies by passing the shared suite.
  Required scenarios: github-migration-restart, github-board, fake-provider

- **PROVIDER-006**: A status-only change creates a fresh review version while retaining revisions and verdicts. Unknown lifecycle, checks and mergeability stay unavailable.
  Required scenarios: same-revision-status, unavailable-status

- **PROVIDER-007**: Only the configured administrator can probe the fixed local provider. A read-capable shareable handshake permits a positive answer. Missing or malformed capabilities, unclassified or local-only data, failure and revocation yield no provider details.
  Required scenarios: admin-probe, denied-before-launch, restricted-reply, revoked-before-delivery

## Plan

1. Propose the process contract and check synthetic wire fixtures.
2. Integrate host confinement, durable sync, policy and GitHub migration.
3. Extend review and run conformance and user-facing regression checks.

## Adversarial review

A fresh reviewer traced the board source store and the separate desktop feed.
The proposed protocol now revalidates individual versions before delivery,
fences interrupted scans and treats an unconfirmed write as uncertain.
Regression scenarios must include a queued delivery during reclassification,
a lost acknowledgement followed by another edit, and an expired cursor during
a full reconciliation. The review identified these as host integration tests.

## Probe ordering

| Observation | Registration and audit | Product |
| --- | --- | --- |
| Busy or wrong identity | Leave ownership unchanged | Unavailable |
| Start record fails | Block new launches. A retained control still gets an authorized cleanup attempt | Audit error |
| Admission lost before launch | Record no launch | Deny |
| Start fails | Record start failure | Unavailable |
| Child starts | Registration holds its control before any wait. The attempt continues if the waiter disconnects. | Wait |
| Exchange finishes or times out | Record the exchange and cleanup separately. Only confirmed release clears the control. | Require shareable read and confirmed cleanup |
| Release remains uncertain | Keep control. The next admitted probe retries cleanup only and journals the original operation ID. | Unavailable even if retry confirms release |
| Outcome record fails | Keep any unresolved control | Audit error |
| Delivery | Recheck registration and Cedar | Return only the host projection |
