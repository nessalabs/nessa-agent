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

## Plan

- [x] `protocol` Add `nessaCloudHooks.{list,create,revoke,quota,deadLetters,dismissDeadLetter}` to `protocol/product/{v1.json,manifest.json,surface-hints.json}` with `x-whole` list caps and regenerate `@nessa/client` `NessaCloudHooksApi`.
- [x] `gateway` Implement `crates/nessa-gateway/src/nessa_cloud/webhooks/{domain,application,infrastructure}` (RFC 9180 HPKE + PADME + `ruzstd`, provider signature verifiers, bounded extractors, `VaultHooksStore`, signed HTTP control client, binary WebSocket stream worker, `ResumeSession` + `EventBinding::admit` turn admitter, durable audit) and compose in `nessa-server`.
- [x] `desktop` Add `Settings › Connections › Webhooks` (`webhooks-tab.tsx`, `webhook-create-dialog.tsx`, `nessa-cloud-webhooks-gateway.ts`), coherence fixture screen, and end-to-end Chromium evaluation story `verification/eval/desktop/stories/nessa-cloud-webhooks.ts`.

## Verification

- Rust integration tests in `crates/nessa-gateway/tests/nessa_cloud/webhooks.rs` covering `NCHOOK-001`, `NCHOOK-002`, and `NCHOOK-003`.
- `crates/nessa-hpke/tests/sealing.rs`: the RFC 9180 ChaCha20-Poly1305 vector, a value sealed before the `hpke` crate was used, and refusals.
- Vitest tests in `packages/nessa-client/src/presentation/nessa-cloud-hooks-api.test.ts`, `src/desktop/settings/adapters/nessa-cloud-webhooks-gateway.test.ts`, and `src/desktop/settings/ui/webhooks-tab.test.tsx`.
- End-to-end Chromium evaluation story `verification/eval/desktop/stories/nessa-cloud-webhooks.ts` and desktop coherence suite `verification/desktop/scripts/coherence.mjs`.
