# Feature: Webhook synthetic credential and conversation sharing

## User intent

From [webhook-outbox.md](../../../docs/state/services/gateway/webhook-outbox.md): issuing a synthetic integration credential for webhook capture withholds its secret (`secretUnavailable: true`), sharing a conversation grants read access across browser turns, and `conversation.webhookCursor` refuses queries when no webhook receiver is configured for that credential.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| WEBHOOK-001 | Synthetic integration credentials withhold their secret, support sharing a conversation across a desktop turn, and refuse `conversation.webhookCursor` with `invalid_request` when no webhook receiver is configured. | `spec-test: verification/eval/desktop/stories/webhook-capture.ts` |

## Scenarios

- `webhook-synthetic-credential-withholds-secret-and-shares-conversation` (`WEBHOOK-001`): issue an integration credential verifying `secretUnavailable: true`, create and share a conversation with read access, send a turn through the desktop workspace, verify the turn commits on the gateway, and verify `conversation.webhookCursor` rejects with `invalid_request` when no webhook receiver is configured.
