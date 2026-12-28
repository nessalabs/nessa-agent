# Webhooks through Nessa Cloud

## User intent

A person signed in to Nessa Cloud opens `Settings › Connections › Webhooks` and makes an address for a chat. Another service, such as GitHub, Linear, Stripe or Sentry, sends its webhooks there. Each one starts a message in that chat, also when the computer was off as it arrived. Nothing listens on the computer. Nessa Cloud keeps each webhook locked for this computer until the gateway has it, and can't read what waits.

## Requirements

- **NCHOOK-002**: Before a webhook starts a turn, its signature is checked with that address's signing secret in constant time (GitHub `X-Hub-Signature-256`, Linear `Linear-Signature`, Stripe `Stripe-Signature` within 300 s of its arrival, Sentry `Sentry-Hook-Signature`, Custom `X-Nessa-Signature`, or the plain secret in `X-Nessa-Webhook-Secret`, or the signature of Nessa Cloud's GitHub App). A second signature header is refused. At most 16 KiB of it go into the message. An address starts at most 10 turns in 15 minutes. The person who made it must still be allowed to write in the chat (`sessions.change`, asked of Cedar each time). What fails is set aside with its reason, and the next webhook goes on.
  Required scenarios: signature-verifiers-and-16kib-extraction-bound, github-through-nessa-cloud-is-checked-and-read, the-id-that-nessa-cloud-signs-for-comes-from-the-address, a-hook-starts-ten-turns-in-fifteen-minutes, an-audit-that-cannot-be-written-holds-the-webhook
- **NCHOOK-003**: `webhooks.{list,create,setSigningSecret,revoke,deadLetters,dismissDeadLetter}` need `cloud.manage`, and `create` also a chat the caller can write to. Every read and write of the vault holds only while it is unlocked and the same sign-in lasts. Each change a person asks for is recorded first, and an address that is gone from Nessa Cloud once it is gone, without a secret, an address or a name. Recording the same thing again, as after a stop, succeeds and keeps one record; something else under the same name gets a record of its own. The gateway takes webhooks only while someone is signed in and there is an address or an unfinished change. The settings page shows each address once, the GitHub App's included, and doesn't show whether the gateway listens.
  Required scenarios: the-list-says-who-is-there, an-address-that-cannot-be-audited-does-not-stay, the-protocol-names-the-same-limits, a-full-vault-is-told-as-that-and-only-once, the-same-record-twice-is-one-record, webhooks-settings-tab-creates-and-revokes-hook, the-github-app-is-one-row, the-github-app-is-one-row-in-a-browser, the-github-app-is-one-row-in-a-browser-webkit
- **NCHOOK-004**: The gateway's place is the inbox and the last order it is done with. It is saved in one write with what was set aside and what the person is told is missing, after the turn started and before the webhook is confirmed. An answer that names another inbox starts that one from 0. Orders the service no longer has, though this place never passed them (a vault put back from an older copy), are told as missing. An answer with a gap or a repeat inside it is refused. A stop at any step loses no webhook.
  Required scenarios: every-order-of-stops-loses-no-webhook, an-answer-with-a-gap-or-a-repeat-inside-is-refused, a-place-from-an-older-copy-is-made-good, a-stop-at-every-step-loses-nothing, a-second-stop-at-every-step-loses-nothing, missing-twice-in-one-inbox-is-told-twice, a-gateway-that-is-killed-again-and-again, ten-thousand-in-the-local-cloud
  Model rules: gateway-webhook-hand-over#NothingGoesMissing, gateway-webhook-hand-over#ThePlaceIsTrue, gateway-webhook-hand-over#OneTurnEach
- **NCHOOK-005**: The gateway asks when it starts, when the inbox rings, and every five minutes, and goes on until nothing waits. When something can't be done now (the vault is locked, the disk is full, no network) it stops there, confirms nothing more, and tries again later, also by itself after the vault opens.
  Required scenarios: a-lost-ring-is-made-good, a-locked-vault-holds-everything, a-start-with-a-locked-vault-goes-on-after-it-opens, a-vault-that-cannot-be-read-for-a-while-ends-nothing, a-vault-that-cannot-be-read-at-the-start-ends-nothing, a-later-webhook-never-overtakes
- **NCHOOK-006**: A webhook opens only with this device's own key, for its account, device, address, id and time. One that can't be opened, has no readable content, or came to an address this gateway doesn't know is set aside with its reason and confirmed. Webhooks set aside for the same address and reason are one line with a count. What is saved always fits in the vault: when room is short, the two oldest lines with the same reason become one that keeps both counts, first among the reasons a flood of webhooks can have. So a flood never hides that a turn may have started. Only when each reason has one line left does the oldest go. About 14 addresses fit for one account.
  Required scenarios: a-damaged-webhook-holds-nothing-back, a-flood-of-unsigned-webhooks-takes-one-line, a-flood-hides-no-unconfirmed-turn, a-webhook-opens-only-as-the-one-it-is
- **NCHOOK-007**: Webhooks that Nessa Cloud gave up on after 14 days, or no longer has, are shown to the person once, as at most how many and when this gateway found out, so they can ask the sending service.
  Required scenarios: missed-webhooks-are-told-once
- **NCHOOK-008**: Making an address keeps its request id first. An answer that was lost, or a stop before the address was saved, leaves no address behind that the person can't see: the kept request finds it, and it is removed. Removing works the same way round: it leaves the list at once and is asked for until the service says it is gone. At each start and sign-in both lists are compared: an address only the service has is removed there, and one the service no longer has leaves the list. Each account on this computer has a vault entry of its own, so signing in to another account changes nothing for the first.
  Required scenarios: a-lost-answer-leaves-no-hidden-address, a-removal-is-finished-after-a-stop, another-account-for-a-while-changes-nothing-in-the-first, the-list-of-addresses-is-read-to-its-end-or-not-at-all, both-sides-agree-after-every-start
- **NCHOOK-009**: Nessa makes the signing secret for GitHub and Custom HTTP, and shows it once. Stripe, Linear and Sentry make their own and show it only once they have the address, so the person pastes it after the address exists, or changes it later. Until then a webhook to that address is set aside with that reason. A given secret is never shown again.
  Required scenarios: nessa-makes-a-secret-only-where-the-sender-does-not, a-stripe-secret-is-given-after-the-address-exists, a-secret-that-cannot-be-one-changes-nothing, a-secret-is-pasted-after-the-address-exists
- **NCHOOK-010**: A webhook starts at most one turn. Its chat is chosen and saved before the first try, and a chat that is gone by then is never tried; every later try goes to the saved chat. A chat that can't answer holds the later webhooks until a day has passed and an hour of it was spent trying. Time with the computer off or the vault locked counts as five minutes at most, and the count is saved with the chat. Only a dispatched turn counts as started; a chat that settled without one sets the webhook aside. When the record says a turn was attempted and not whether it began, or the chat is gone or its record can never be read, the webhook is set aside as one that may have started, with its chat, and the next one goes on. A different message under an event id that was used before is set aside too. The turn is found by the sender's event id, or by Nessa Cloud's webhook id when there is none.
  Required scenarios: a-stop-while-the-turn-starts-holds-nothing-back, each-refusal-is-set-aside-with-its-chat, a-chat-that-is-gone-before-the-first-try-is-never-tried, only-what-can-pass-makes-a-webhook-wait, the-issue-moves-between-two-tries, a-used-event-id-with-another-message-is-set-aside, a-repeat-without-an-event-id-starts-one-turn, the-same-event-sent-again-starts-nothing-and-says-nothing, a-chat-that-stays-away-holds-for-one-day-at-most, a-day-with-the-computer-off-does-not-count-as-trying, a-day-with-the-vault-locked-does-not-count-as-trying, a-gateway-that-never-runs-long-still-gives-up-in-the-end, a-clock-that-is-set-back-does-not-make-the-day-longer
  Model rules: gateway-webhook-turn#OneTurnInOneChat, gateway-webhook-turn#StartedIsTrue, gateway-webhook-turn#AsideIsTrue, gateway-webhook-turn#AlwaysAWayOn
- **NCHOOK-011**: The inbox's socket also says when an invitation changed, so the gateway keeps it open while someone is signed in and the vault is open, also without an address. A ring says where to look: at webhooks, at invitations, or everywhere when the socket opens. A word this gateway doesn't know is passed over. Without an address nothing is asked for.
  Required scenarios: invitations-are-heard-of-also-without-an-address, news-of-an-invitation-takes-no-webhooks, the-bell-rings-and-says-when-it-no-longer-can

A webhook from Nessa Cloud's GitHub App is signed for an id that the website and the
gateway both derive from the address: SHA-256 of its secret part, as base64url.

| Fact | Owner |
|---|---|
| What waits, its order, what was given up on | Nessa Cloud |
| How far this gateway is, its addresses' chats, signing secrets and what was set aside | one vault entry of this gateway |
| Which chat a webhook goes to | the vault entry, saved before the first try |
| Whether a webhook started a turn | the chat's record of commands |
| Whether the sign-in still counts | the pass of the sign-in |

No code reads the state or the addresses from before the inbox. People make their
addresses again ([how](https://claude.ai/artifact/EWBGvHnNkFZBj1bZ4jEsdZ)).

Nessa Cloud is told which service an address is for, never the name the person gave it.

## Plan

- [x] `place` The state models of the hand-over and of a webhook's turn, and the decision about each answer.
- [x] `inbox` Take, save and confirm over the client for Nessa Cloud, with the signed socket's ring.
- [x] `secret` The signing secret that the sending service makes, given after the address exists.

## Verification

- State and model: [Taking webhooks from Nessa Cloud](../../../docs/state/services/gateway/webhook-hand-over.md) and [Starting a webhook's turn](../../../docs/state/services/gateway/webhook-turn.md), with controls that break each rule.
- `crates/nessa-gateway-cloud/src/nessa_cloud/webhooks/domain/place.rs`: a stop after every step of a round, with arrivals and late confirmations between rounds, over two inboxes of three webhooks.
- `crates/nessa-gateway-cloud/tests/nessa_cloud/webhooks/`: the whole worker against an inbox, a vault and chats in memory. It stops at every step of a morning of eight webhooks, and again at every step of the round after that; at every step of making and removing an address; and signs out at every step of both.
- `an_address_that_is_not_there_is_gone_also_after_a_lost_answer` in `service_inbox.rs`: an address that the service doesn't have is removed, also when the first answer was lost (NCHOOK-008).
- `crates/nessa-gateway-cloud/tests/external_events/cloud_hooks.rs`: the same with real chats, Cedar and the durable record of commands, closed and opened again.
- Vitest: `packages/nessa-client/src/protocol/answer-rules.test.ts`, `src/desktop/settings/adapters/nessa-cloud-webhooks-gateway.test.ts`, `src/desktop/settings/ui/webhooks-tab.test.tsx`.
- Evaluation story `verification/eval/desktop/stories/nessa-cloud-webhooks.ts`, and the `settings-webhook*` screens of the coherence probe.
