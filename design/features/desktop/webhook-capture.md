# Feature: Webhook synthetic credential and conversation sharing

## User intent

From [webhook-outbox.md](../../../docs/state/services/gateway/webhook-outbox.md): a new integration credential answers its secret once and a retried issue withholds it (`secretUnavailable: true`); a credential with no active webhook receiver is not a share target (`share_target_not_paired`, the receiver binding rule in `nessa-conversation` `share_grants.rs`); and `conversation.webhookCursor` refuses queries on a gateway that runs no webhook receiver. Sharing with a paired party is covered by the enterprise peer-grant stories.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| WEBHOOK-001 | An integration credential answers its secret only on its first issue (a retry with the same request id answers `secretUnavailable: true`), sharing a conversation with a credential that has no active webhook receiver is refused `share_target_not_paired`, and a gateway with no webhook receiver refuses `conversation.webhookCursor` with `conversations_not_configured`. | `spec-test: verification/eval/desktop/stories/webhook-capture.ts` |

## Scenarios

- `webhook-credential-secret-once-and-unpaired-share-refused` (`WEBHOOK-001`): issue an integration credential and read its secret, retry the same request id and read `secretUnavailable: true` for the same credential, settle one turn in an owner chat, then check that sharing it with the credential is refused `share_target_not_paired` and `conversation.webhookCursor` is refused `conversations_not_configured`.
