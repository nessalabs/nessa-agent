# Codex image input (#778)

The Codex ACP adapter advertises image prompts. The gateway fits uploads
before sending them through the shared ACP image transport. The existing
digest checks, message budgets and capability negotiation still apply.

## Capability agreement

| Effective image limits | Injected source | Harness image offer | Behavior |
| --- | --- | --- | --- |
| Absent | Either | Either | No image admission |
| Present | Absent | Either | No image admission |
| Present | Present | Negotiated absent | Typed refusal before source read or prompt dispatch; text remains usable |
| Present | Present | Negotiation pending | Existing shared admission may read bytes; worker waits for negotiation and refuses dispatch if absent |
| Present | Present | Negotiated present | Read verified bytes through the existing bounded source and send image content blocks in attachment order |

The conversation capability also asks the attachment owner whether it prepares
images for that conversation's own agent and model (CATALOG-010). The upload
normalizer reads the model's image limits from the gateway's current catalog
snapshot on each upload; a ticket is fitted to the model the conversation had
when the ticket was issued. For an image-capable Codex model with no recorded limits the gateway applies
the SDK ACP vendor registry’s default profile during model resolution. The provider, listing and
upload normalizer use that same resolution.

| Conversation's model | Model and harness offer images | Conversation behavior |
| --- | --- | --- |
| Has no effective image limits | Yes | agents.list model imageInput false and conversation imageInput false; image ticket refused; text usable |
| Has explicit or fallback image limits | Yes | agents.list model imageInput true, conversation imageInput true; image ticket admitted and fitted to that model |

Codex construction derives input modality from `AcpConfig.images`, matching Claude's existing ownership. Runtime negotiation remains the shared worker's responsibility. The fallback matches Terra's existing delivery budget of PNG or JPEG,
5,000,000 bytes after base64 encoding (3,750,000 bytes before encoding)
and a 2,048-pixel longest edge. These are Nessa delivery limits. They apply
to each prepared image. Explicit model settings take precedence, including
unsupported encodings. Text-only models remain text-only.

## Verification

The CATALOG-010 evaluation checks listing, upload, send and receipt of a
synthetic PNG by a mock Codex agent on GPT-6 Astra and by Claude. It also
checks the refusal for OpenCode. The server tests check byte, encoding and
edge limits across the Codex models.

Verified October 12 against source base `a2084194743e41cd9b0ffd62c6a7cb93494cc77f` and pinned Codex ACP 1.12.0. The native Swift client selected Terra from `agents.list`, uploaded a synthetic PNG through the ticketed HTTP path, sent its reference, read the completed history and retrieved its local cached bytes. The real model described the blue background, red circle on the left and yellow square on the right. The disposable conversation was deleted after the check. No personal image was uploaded. This validates one synthetic PNG; physical-device camera, dictation, and other image formats remain outside that live check.

The full SDK check passed 1,190 library, 444 application, 257 domain, 67 infrastructure and 39 doc tests, with existing ignored tests. All-target SDK Clippy with warnings denied, formatting, documentation checks and the gateway build passed. Reverting the binding input and removing the Terra profile independently failed their intended regressions. A fresh independent implementation review found no actionable findings. The project-board CLI token lacks project scope; issue tracking is retained through #778.
