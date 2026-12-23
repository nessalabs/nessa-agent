# Nessa Cloud encrypted incoming webhooks

## User intent

A person signed in to Nessa Cloud opens `Settings › Connections › Webhooks` (`#2071`) to create encrypted incoming webhooks (`https://eu1.hooks.nessalabs.ai/hooks/whk_...`) that deliver GitHub, Linear, Stripe, Sentry, or custom HTTP webhook events directly into a chosen Nessa conversation without opening inbound ports on their machine. When signed out, `Settings › Connections › Webhooks` explains why sign-in is required and opens `NessaCloudSignInDialog`.

The gateway generates and stores a dedicated local X25519 HPKE inbox keypair (`N-1` rotation by 8-byte `key_id = SHA-256(inbox_pk)[..8]`) encrypted inside `nessa_vault`, registers each hook with the Nessa Cloud webhook inbox using the gateway's Ed25519 identity and verified `hooksAdmissionToken`, opens a persistent binary WebSocket (`/v1/inbox/stream`) only while Nessa Cloud is connected and at least one hook is active, decrypts RFC 9180 HPKE (`DHKEM(X25519, HKDF-SHA256)` + `HKDF-SHA256` + `ChaCha20Poly1305`) + PADME + bounded `zstd` deliveries locally, verifies the provider's HMAC/signing secret without trusting unverified relay payloads, formats a bounded `<= 16 KiB` summary turn, re-authorizes the hook creator's current credential and Cedar `conversation.write` permission through `ResumeSession` and `EventBinding::admit`, selectively acknowledges terminal/delivered sequences, and records rejected or unroutable deliveries in a bounded local dead-letter queue and durable private audit log.

## Requirements

- **NCHOOK-001**: The gateway opens sealed `nessa-hooks` envelopes using RFC 9180 Base mode (`DHKEM(X25519, HKDF-SHA256)` + `HKDF-SHA256` + `ChaCha20Poly1305`, `info = "nessa-hooks-hpke-v1"`, canonical AAD `"nessa-hooks-v1" || gateway_key || key_id || hook_len_u16_be || hook_id || seq_u64_be || received_at_u64_be`), PADME 4-byte length unpadding, and bounded `zstd` decompression (`<= 2 MiB + 36 KiB`), resolving `key_id` across current and `N-1` rotated X25519 inbox keys stored generation-fenced in `nessa_vault`.
  Required scenarios: hpke-envelope-roundtrip-and-reference-vector, key-rotation-opens-previous-key-id, tampered-aad-or-oversized-zstd-rejected
- **NCHOOK-002**: Every decrypted delivery must pass constant-time per-hook signature verification (GitHub `X-Hub-Signature-256`, Linear `Linear-Signature`, Stripe `Stripe-Signature` within 300s of authenticated `received_at`, Sentry `Sentry-Hook-Signature`, or Custom `X-Nessa-Signature` / `X-Nessa-Webhook-Secret`, rejecting duplicate signature headers), deterministic `<= 16 KiB` structured extraction, a per-hook turn budget (`10` turns per `15` minutes and `20` per wake drain), and fresh `ResumeSession` + `EventBinding::admit` Cedar `conversation.write` authorization before advancing a conversation; invalid signatures, budget overflows, revoked credentials, or missing conversations record a bounded dead-letter entry and selectively ACK `seq` so poison deliveries never stall subsequent hooks, while transient local storage failures withhold ACK for replay.
  Required scenarios: valid-provider-signatures-admit-conversation-turn, duplicate-or-invalid-signature-dead-lettered-and-acked, turn-budget-and-missing-conversation-dead-lettered, revoked-creator-credential-refused
- **NCHOOK-003**: `nessaCloudHooks.{list,create,revoke,quota,deadLetters,dismissDeadLetter}` enforce Cedar `credential.manage` (plus target conversation writability on `create`), fence all vault reads and writes by unlock generation, return the 32-byte signing secret only once on `create`, write durable secret-free audit records, stop the background inbox stream immediately when signed out, locked, or when the last hook is revoked, and drive `Settings › Connections › Webhooks`.
  Required scenarios: create-list-quota-revoke-and-dead-letter-lifecycle, stream-idle-when-signed-out-or-empty, webhooks-settings-tab-creates-and-revokes-hook

## Next: the inbox in Nessa Cloud

The gateway moves from nessa-hooks to the inbox in Nessa Cloud
([contract](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/inbox/inbox.md)).
This section is the plan. The rules above describe the code until that step lands,
and the ones below then take the place of NCHOOK-001 and of what NCHOOK-002 and 003
say about sequences, keys and the stream.

- **NCHOOK-004**: The gateway's place is the inbox and the last order it is done with. It is saved in one write with what was set aside and what the person is told is missing, after the turn started and before the webhook is confirmed. An answer that names another inbox starts that one from 0. Orders the service no longer has, though this place never passed them (a vault put back from an older copy), are told as missing. An answer with a gap or a repeat inside it is refused. A stop at any step loses no webhook.
  Required scenarios: every-order-of-stops-loses-no-webhook, an-answer-with-a-gap-or-a-repeat-inside-is-refused, a-place-from-an-older-copy-is-made-good, a-stop-at-every-step, ten-thousand-in-the-local-cloud
  Model rules: gateway-webhook-hand-over#NothingGoesMissing, gateway-webhook-hand-over#ThePlaceIsTrue, gateway-webhook-hand-over#OneTurnEach
- **NCHOOK-005**: The gateway asks when it starts, when the inbox rings, and every five minutes, and goes on until nothing waits. When something can't be done now (the vault is locked, the disk is full, no network) it stops there, confirms nothing more, and tries again later.
  Required scenarios: a-lost-ring-is-made-good, a-locked-vault-holds-everything, a-later-webhook-never-overtakes
- **NCHOOK-006**: A webhook opens only with this device's own key, for its account, device, address, id and time. One that can't be opened, has no readable content, or came to an address this gateway doesn't know is set aside with its reason and confirmed.
  Required scenarios: a-damaged-webhook-holds-nothing-back, a-webhook-for-another-address-is-set-aside
- **NCHOOK-007**: Webhooks that Nessa Cloud gave up on after 14 days, or no longer has, are shown to the person once, as at most how many and when this gateway found out, so they can ask the sending service.
  Required scenarios: missed-webhooks-are-told-once
- **NCHOOK-008**: Making an address keeps its request id first. An answer that was lost, or a stop before the address was saved, leaves no address behind that the person can't see: the kept request finds it, and it is removed. Removing works the same way round: it leaves the list at once and is asked for until the service says it is gone.
  Required scenarios: a-lost-answer-leaves-no-hidden-address, a-removal-is-finished-after-a-stop
- **NCHOOK-009**: A person can give the sending service's own signing secret, for services that make it themselves (Stripe, Linear, Sentry). Nessa makes one only when none is given. A given secret is never shown again.
  Required scenarios: a-stripe-secret-is-accepted, a-given-secret-is-never-answered
- **NCHOOK-010**: A webhook starts at most one turn. Its chat is chosen and saved before the first try, and every later try goes to that chat. Only a dispatched turn counts as started; a chat that settled without one sets the webhook aside. When the record says a turn was attempted and not whether it began, or the chat is gone or its record can never be read, the webhook is set aside as one that may have started, with its chat, and the next one goes on. A different message under an event id that was used before is set aside too. The turn is found by the sender's event id, or by Nessa Cloud's webhook id when there is none.
  Required scenarios: a-stop-while-the-turn-starts-holds-nothing-back, a-refused-turn-is-set-aside, a-damaged-chat-record-holds-nothing-back, the-issue-moves-between-two-tries, a-used-event-id-with-another-message, a-repeat-without-an-event-id
  Model rules: gateway-webhook-turn#OneTurnInOneChat, gateway-webhook-turn#StartedIsTrue, gateway-webhook-turn#AsideIsTrue, gateway-webhook-turn#AlwaysAWayOn

A webhook from Nessa Cloud's GitHub App is signed for an id that the website and the
gateway both derive from the address: SHA-256 of its secret part, as base64url.

| Fact | Owner |
|---|---|
| What waits, its order, what was given up on | Nessa Cloud |
| How far this gateway is, its addresses' chats, signing secrets and what was set aside | one vault entry of this gateway |
| Which chat a webhook goes to | the vault entry, saved before the first try |
| Whether a webhook started a turn | the chat's record of commands |
| Whether the sign-in still counts | the pass of the sign-in |

What goes away with it: the inbox key pair and its rotation, the binary socket, the
window of confirmed sequences, `ruzstd`, and the registration with an admission
token. No code reads the older state or addresses. People make their addresses
again ([how](https://claude.ai/artifact/EWBGvHnNkFZBj1bZ4jEsdZ)).

## Plan

- [x] `protocol` Add `nessaCloudHooks.{list,create,revoke,quota,deadLetters,dismissDeadLetter}` to `protocol/product/{v1.json,manifest.json,surface-hints.json}` with `x-whole` list caps and regenerate `@nessa/client` `NessaCloudHooksApi`.
- [x] `gateway` Implement `crates/nessa-gateway/src/nessa_cloud/webhooks/{domain,application,infrastructure}` (RFC 9180 HPKE + PADME + `ruzstd`, provider signature verifiers, bounded extractors, `VaultHooksStore`, signed HTTP control client, binary WebSocket stream worker, `ResumeSession` + `EventBinding::admit` turn admitter, durable audit) and compose in `nessa-server`.
- [x] `desktop` Add `Settings › Connections › Webhooks` (`webhooks-tab.tsx`, `webhook-create-dialog.tsx`, `nessa-cloud-webhooks-gateway.ts`), coherence fixture screen, and end-to-end Chromium evaluation story `verification/eval/desktop/stories/nessa-cloud-webhooks.ts`.
- [x] `place` The state models of the hand-over and of a webhook's turn, and the decision about each answer.
- [ ] `inbox` Take, save and confirm over the client for Nessa Cloud, with the signed socket's ring. Everything of nessa-hooks is removed in the same step. Needs the `gateway` and `socket` steps of [the client](cloud-client.md).

## Verification

- State and model: [Taking webhooks from Nessa Cloud](../../../docs/state/services/gateway/webhook-hand-over.md) and [Starting a webhook's turn](../../../docs/state/services/gateway/webhook-turn.md), with controls that break each rule.
- `crates/nessa-gateway/src/nessa_cloud/webhooks/domain/place.rs`: a stop after every step of a round, with arrivals and late confirmations between rounds, over two inboxes of three webhooks.
- Rust integration tests in `crates/nessa-gateway/tests/nessa_cloud/webhooks.rs` covering `NCHOOK-001`, `NCHOOK-002`, and `NCHOOK-003`.
- `crates/nessa-hpke/tests/sealing.rs`: the RFC 9180 ChaCha20-Poly1305 vector, a value sealed before the `hpke` crate was used, and refusals.
- Vitest tests in `packages/nessa-client/src/presentation/nessa-cloud-hooks-api.test.ts`, `src/desktop/settings/adapters/nessa-cloud-webhooks-gateway.test.ts`, and `src/desktop/settings/ui/webhooks-tab.test.tsx`.
- End-to-end Chromium evaluation story `verification/eval/desktop/stories/nessa-cloud-webhooks.ts` and desktop coherence suite `verification/desktop/scripts/coherence.mjs`.
