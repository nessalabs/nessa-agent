# Phone send

Shared by the owner-phone gateway ([#811](https://github.com/nessalabs/nessa-agent/issues/811))
and the phone outbox ([#269](https://github.com/nessalabs/nessa-agent/issues/269)).
The wire is the current product socket. This page names the fields both sides
use and the five states the outbox renders from them.

## Call

The phone uses the retained session from
[#782](https://github.com/nessalabs/nessa-agent/issues/782): `ReaderAccess`,
`ReadStop`, and a budget, on the pinned product session
(`RetainedCache::read`). `sessions.send` and `sessions.getReceipt` are
requests on that session. The assistant reply arrives later as a
view of `sessions.followView`
(`RetainedCache::follow`). Cedar admits the session.

## Request

`sessions.send` takes `SessionSendParams`.

| Field | Rule |
| --- | --- |
| `requestId` | The phone generates it. One command id for this principal. This is the idempotency key. |
| `turnId` | The phone generates it. The turn id, kept with the request. |
| `sessionId` | The owned conversation. An empty conversation is a valid target. |
| `text` | The message. Empty only when `attachments` holds an image. At most 49152 UTF-8 bytes, and at most 55296 once written as JSON. A phone built on an older native package stops at 8192. |
| `attachments` | Images already uploaded, in order. Each is `digest` (`sha256:` and 64 lowercase hex digits), `mediaType` (`image/png`, `image/jpeg`, `image/gif`, or `image/webp`), and `size` (1 through 5 MiB). The bytes travel on `attachments.beginUpload` and `PUT /attachments`. |
| `files` | An empty list. |

## Answer

`sessions.send` returns `SessionReceipt`: the same `turnId` and
`disposition` `queued`, `injected`, or `settled`. A refusal is a
`SessionErrorCode` and carries no receipt.

## Lookup

After a lost reply, `sessions.getReceipt` reads the outcome. The params repeat
the send: `operation` `submit`, `sessionId`, `requestId`, `turnId`,
`text`, `attachments`, and `files`. The call writes nothing and does not
enqueue. The result is `SessionsGetReceiptResult`: `found`, and when `found`
is true, `stage` (`accepted`, `attempted`, `settled`) and, once settled,
`outcome`.

That lookup is the command receipt on main
([command creation](command-creation.md)). `codex/268-command-receipts` and
`codex/268-semantic-consumer` are not in main.

## States

| State | When |
| --- | --- |
| `accepted` | `disposition` is `queued`, or lookup `stage` is `accepted`. |
| `running` | `disposition` is `injected`. |
| `done` | `disposition` is `settled`, or lookup `stage` is `settled` and `outcome` is `dispatched`. The assistant text is the later view for `turnId`. |
| `failed` | The send returns a `SessionErrorCode`, or lookup `stage` is `settled` and `outcome` is `no_effect`, `refused_after_save`, or `unavailable_after_save`. |
| `unknown` | The send answer was lost and lookup `found` is false; the lookup itself failed; lookup `stage` is `attempted`; or the send returned `submission_unresolved`. |

A submit lookup settles as `dispatched`, `no_effect`, `refused_after_save`, or `unavailable_after_save`. `withdrawn`, `cancelled`, and `already_final` are `turns.stop` outcomes; a submit lookup does not return them.

`submission_unresolved` is a restored `Attempted` receipt
([command creation](command-creation.md), row M4). The effect may have
happened. The outbox keeps this `requestId` and does not send another.

## Replay

The same `requestId`, `turnId`, `sessionId`, `text`, and attachments
in the same order return the original receipt. The gateway does not enqueue
a second turn.

A different conversation, turn, text, attachment, or operation under that
`requestId` is `request_reused`. Nothing new is enqueued. The lookup
sends the same bytes; a different fingerprint is `request_reused`, and
`found` stays unset.
