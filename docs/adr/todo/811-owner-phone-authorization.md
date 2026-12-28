# 811. First-party phones hold an explicit owner conversation capability

## Purpose

An owner authorizes their phone once to read and manage current and future owned conversations. This capability preserves the existing per-conversation sharing rules for other devices and peers. Implementation remains in progress; the Auth foundation alone does not establish a connected phone or first Send.

- **Date:** 2026-10-13
- **Status:** accepted
- **Issue:** [#811](https://github.com/nessalabs/nessa-agent/issues/811)

## Context

Existing device pairing deliberately delegates one read capability and requires a share for each conversation. A freshly created empty conversation is absent from the product summary list, although real creation already publishes an empty transcript stream and committed snapshot. Sharing a list cannot provide owner authority over future conversations. A coarse conversation write action also covers ancillary administration, so action grants alone cannot express the requested phone boundary.

## Decision

Auth owns a separate OwnerPhoneReadWrite class, its complete ordered capability set, signed exact device request and durable original-request ledger. The exact original bootstrap credential admits creation, replay, staging and publication. The issued device uses its private native key with its public credential ID for protected product and native read connections. Canonical Auth enrollment and its remembered receiver receipt durably own purpose once; current delegated Auth and current receiver agreement establish the distinct OwnerPhone reader. The purpose Cedar policy decided methods, approval mode and linked files until the [amendment of 2026-12-28](#the-phone-is-its-owner). Current signed purpose and original receiver holding admit a first-party reader only after the canonical linkage policy passes. The shared ConversationAccessPolicyEvaluator then decides actual conversation Read/Act/Locate and catalogue List from current metadata, including deletion. Device and peer readers remain separate paired subjects with their existing share roles. Existing peer/device share roles, tool approval and revocation remain separate authorities.

## The phone is its owner

Amended 2026-12-28 by [#3101](https://github.com/nessalabs/nessa-agent/issues/3101).
The boundary this record first drew, chats and tasks without administration, is
gone: a paired phone may do whatever its owner may. `OwnerPhoneReadWrite` gives
every permission the owner holds, and the purpose Cedar policy answers one
question, `phone.act`: does the pairing still name this owner, organization,
membership, gateway and receiver. It has no list of methods, no Ask-only start,
no refusal of linked files and no `conversation.remember`. Which chat, board or
machine the phone reaches is decided by the policies that decide it for the
desktop, for the same principal.

A list of what a phone may call was a second authority beside the permissions.
Each new part of Nessa was closed to the phone until someone added it there, and
the owner could do nothing about it. The price is that a phone someone else can
unlock is the owner until it is removed in Devices, and that a paired phone may
approve another device. A phone paired before signed fewer permissions, is named
among the credentials to make again, and is paired once more.

## Pairing by code

Amended 2026-10-26. The owner phone can also be enrolled by the ordinary code
pairing, not only by a signed original request. The owner's window creates
`pairing.create {"enrollee": "ownerPhone"}`; the phone redeems the code over
the pinned, channel-bound PAKE as any device does; the owner compares the
claimed key's fingerprint on the desktop and approves that exact key. The
issued credential holds the class's complete capability set, and the same
purpose, Cedar policy and receiver checks below apply to it.

`PairingRecord::owner_approved_key` is the one place that says an
enrollment's key is owner-approved: the signed original's key, or the claimed
key once the owner approved it. `OwnerPhonePurpose` asks it, so a code-paired
phone and a signed one are the same reader. A record made for a signed
original admits no code attempt, and a record redeemed by code takes no signed
approval. A device client accepts an owner-phone invitation
(`ConsentClass::accepts`); a peer client does not.

Why this is the same consent: the signed path's strength is that the key
reaches the gateway only through the owner's own session. Here OPAQUE proves
the phone held the code and is talking to the real gateway, and the owner
approves only the exact key that won the code, after comparing fingerprints.
A person who saw the code and claimed first is the key the desktop shows, so
the fingerprint comparison is what the owner's consent rests on. The code is
single use with charged attempts.

## Pairing by account introduction

Amended 2026-12-10 by [ADR 2111](2111-account-introduced-phone-pairing.md).
A phone signed in to the owner's Nessa Cloud account can also start an owner
phone enrollment without a code. It presents a statement signed by its own
device key, binding the gateway's native key and the TLS key it proves on the
connection. The gateway checks the phone against the device list of the account
it is signed in to and creates an
`OwnerPhoneReadWrite` record that starts Claimed by that key
(`PairingRecord::new_account_introduced`). From there it is code pairing's
record: the owner compares the fingerprint and approves the exact key with
`pairing.approve`, and `owner_approved_key` answers that key only after the
approval. The account check proves who is asking; it never consents.

## Lifecycle

This table is the order for authorizing an owner phone and for the connection that follows. `SessionCloseReason` stays the wire reason. `connection_outcome` in `crates/nessa-protocol/src/product_contract/outcome.rs` is the only projection of a reason, or of a close that carried none, into what the client does next. `retryable()` stays on the reason and is not copied into that projection. A command that already happened is idempotent success; it is not a close and it does not end the session.

A wildcard listener is published as the configured `native.advertisedAddress` on the configured port. A specific bind is published as itself only after the same Auth endpoint validation. An absent listener, a configured port of zero, an unspecified address, or a wildcard with no advertised address discloses nothing. Binding port zero assigns an ephemeral port; that port is not published and is not stored in an authorization. An advertised address is a unicast host a phone can open TCP to. An IPv6 link-local address is refused for both bind paths: its numeric scope is local to the gateway and cannot identify an interface on the phone. Auth owns host validation for discovery, context construction, and signed request construction; composition adds only the wildcard family and non-loopback requirements. Concrete loopback remains available for local clients. IPv4-mapped IPv6 addresses are checked by their IPv4 host meaning. The IPv4 this-network block `0.0.0.0/8` and the IPv4 limited broadcast `255.255.255.255` are refused because a phone cannot open TCP to them. The process does not look up a route.

A phone's answer may be remembered (`nessa.remember.allow`, `nessa.remember.deny`) as its owner's may: the permission-rule catalog reads the phone as the owner.

| From | Event | Who | Client | Evidence |
| --- | --- | --- | --- | --- |
| no original | `phone.authorize` commits the signed request | owner | success; this is the first commit, not a repeat | `PairingTransition`: before Available, after Approved, event `OwnerPhoneApproved`, owner actor, time |
| Approved | the same `phone.authorize` bytes | owner | success; activation continues | may draw a stage and append `Stage`; it does not append another approval |
| Staging | the same `phone.authorize` bytes | owner | success; activation continues | may append the receiver and activation transitions still missing; no new invitation |
| Active | the same `phone.authorize` bytes | owner | idempotent success; no new entropy | no draw and no append |
| Terminal | the same `phone.authorize` bytes, or deny or cancel again | owner | idempotent success | the stored terminal record; no draw and no append |
| Available, Approved, or Staging | owner denies or cancels | owner | terminal revoke | `End(Denied)` or `End(Cancelled)`, owner actor; the first cause stays. Deny on Active is refused. Active cancel is the next row |
| Active | owner cancels, or the credential is revoked | owner, or the credential authority | terminal revoke | an Active cancel correlates `CredentialTransition` cause Explicit, same actor and second; an independent revoke is event `CredentialRevoked` |
| Available, Claimed, Approved, or Staging | the deadline is due | system | terminal revoke of that attempt; Active is left as it is | `End(Expired)`, system actor; Active and Terminal return no new transition |
| Available | startup loses the unapproved invitation | system | terminal revoke of that attempt | `End(Restarted)`, system actor |
| ready session | the credential is revoked or expired | credential authority | terminal revoke (`credential_revoked`, `credential_expired`) | `session.terminated`, then the socket closes; the credential transition is the audit; the close writes none |
| ready session | access is unavailable or a stale revision; host cleanup closes every product socket at process stop (`ProductRouteState::close_sockets`) | gateway | retryable (`temporary_unavailable`); the authorization stays | `session.terminated`; no pairing write. The shutdown report is separate and is not a session reason |
| ready session | any other access error, or a passive-read refusal | Cedar for the read; other access errors through `close_reason` | terminal revoke (`authorization_lost`) | `session.terminated`; no pairing write |
| ready session | a `session.terminated` whose code is `server_shutdown` | the peer that sent it | terminal shutdown; the authorization stays | the frame. This gateway does not construct that code when the process stops |
| any session | handshake timeout, restarting, overloaded, or the transport is interrupted | gateway or the transport | retryable | the close reason only |
| handshake | authentication fails | gateway | terminal revoke (`authentication_failed`); no Ready | no cache delete |
| handshake | the protocol does not match | gateway | terminal protocol (`protocol_incompatible`); the authorization stays; this is not a revoke and not a shutdown | no Ready |
| retained refresh or follow | native session authentication refuses, or the connection closes with a reason | gateway; retained reader consumes the shared projection | only terminal revoke asks pinned status and reports `Refused`; retryable and terminal shutdown report `Unreachable`; terminal protocol reports `Protocol` | the original reason stays transport evidence; the failed read itself does not purge or end authorization |
| retained conversation records | discovery or page reading ends with a published connection outcome | physical connection owner, before per-conversation error handling | the projected failure ends the whole refresh; it cannot become successful incomplete conversation progress | the typed connection cause stays distinct from a conversation's source/shape failure |
| any session | EOF and no valid `session.terminated` | transport | retryable; not a revoke | none; the client does not invent a reason |
| any session | a malformed `session.terminated` | peer | not a client class; a protocol failure; the authorization is unchanged and the event is not queued | none |
| owned conversation | `conversation.setModel` reaches its typed target handler | phone | after the linkage check, the conversation access policy answers for the owner's principal before intent, provider opening and native model control; another person's chat is refused and the journal and model stay | `owner_phone_model_target_refusal_precedes_intent_and_native_control` checks another person's chat and the owner's through the dispatch boundary. |
| owned conversation | `conversation.delete` | owner or the phone | success; the session stays up | `ConversationDeletionAuditRecord`: conversation, before Owned, after Deleted, `CallerRequested`, initiator, surface, correlation |
| tombstone committed | the same delete | that caller | idempotent success | the first audit record; a contradicting record is refused; erasure resumes from the tombstone |
| owned conversation | phone `conversation.answer`, once or to be remembered | phone | the review is answered, and a rule is kept as the owner's when it was asked for | the permission-rule catalog |
| listener | wildcard bind, a fixed port, and a routable `native.advertisedAddress` of that family | configuration | that address and the configured port may be authorized | the signed request stores the endpoint it was shown |
| listener | a specific unicast bind on a fixed port | configuration | that bound address may be authorized after Auth endpoint validation. An advertised address is accepted only for a wildcard of the same family, and only when it is unicast, not loopback, not multicast, not in the IPv4 this-network block, not the IPv4 limited broadcast, and not IPv6 link-local | config parse refusal is the evidence that the setting does not apply |
| listener | no listener, a configured port of zero, or a wildcard with no advertised address | configuration | nothing is disclosed, including after the socket is given an ephemeral port; a new original that names another endpoint conflicts | none |

`authentication_failed`, `credential_revoked`, `credential_expired`, and `authorization_lost` share one next action: stop, and do not retry that authorization. The reason stays the evidence, so a failed proof is not recorded as an owner revoke. A `server_shutdown` frame keeps the authorization and ends this session. This gateway's own process stop is the retryable `temporary_unavailable` close above, not that frame. `protocol_incompatible` keeps the authorization and is not called a shutdown: the process is still up, and a matching client can connect. Plain EOF is retryable because the gateway named no cause. Termination does not delete cached conversations.

The rejected shapes are a route lookup toward a documentation address (it fails with no default route and follows a full-tunnel VPN, and it reads the operating system from inside pairing), one "not retryable" bucket that would drop a phone on a `server_shutdown` frame or a protocol mismatch, and a second client list of the same reasons that also stores `retryable`.

The retained refresh and follow reader uses that same projection for both a native `session.authenticate` error and a close. A `session.terminated` on its connection is the close, and only a terminal revoke asks status again. A temporary authentication failure is not evidence that authority was refused; a protocol mismatch is not an unreachable peer. Both keep authorization and cache data. The retained failure mapping consumes the projected class rather than maintaining a second list of reasons.

The connection/conversation boundary must run before coarsening the error to a `ReadFailure`. A coarse `Protocol` alone cannot distinguish a terminal protocol close from a conversation that could not be read. The record reader therefore preserves published connection outcomes as failures of the whole refresh, and applies its existing incomplete-conversation handling only afterward. This removes the classification loss rather than adding a second reason list or a new recovery state. `source_preparing` still leaves the conversation unread on its usable connection.

`connection_outcome` is the only close-class projection. `connection_outcome_is_the_only_close_class` names every `SessionCloseReason` and a missing reason. The command and endpoint rows stay with `exact_replay_returns_the_stored_original_when_entropy_is_unavailable` (Active, no draw), `owner_phone_delete_retry_returns_the_idempotent_receipt`, `endpoint_publishes_the_configured_address_for_a_wildcard_bind`, `advertised_address_is_a_routable_host_for_a_wildcard_listen`, `session_terminated_is_the_close_reason_and_is_not_queued`, `terminated_session_is_the_close_reason_and_a_malformed_one_is_protocol`, and `plain_eof_stays_an_untyped_close_and_a_bad_termination_is_protocol`.

## Native product settlement ordering

The physical owner settles all unfinished tickets as one batch. Ticket locks
exclude observers while its single completion wake runs; the owner then reads
the effective failure and publishes the batch without another injected callback.
This order lets a completion-wake panic replace cancellation before immutable
settlements become observable. Previously completed factual responses remain
facts, and a decoded failure keeps precedence over a later callback panic.
A broken injected wake port cannot become a second settlement owner: its waiter
asks for stop and waits for publication through a private per-ticket condition
variable. That condition variable carries synchronization only; the ticket's
immutable completion and the physical owner's dispatch record remain authority.

| Ordering | Settlement and close | Regression |
| --- | --- | --- |
| Explicit stop, successful stop wake, completion wake panics | Active dispatch is Uncertain(WorkerPanicked); queued work is NotDispatched(WorkerPanicked); close reports WorkerPanicked | `completion_wake_failure_settles_the_whole_batch_with_the_effective_cause` |
| Decoded failure, later stop, completion wake panics | Pending tickets and close retain the decoded failure | `completion_wake_failure_preserves_a_decoded_failure_and_factual_response` |
| Factual response before stop and completion-wake panic | Original response remains unchanged; unfinished batch uses WorkerPanicked | `completion_wake_failure_preserves_a_decoded_failure_and_factual_response` |
| A waiter's revision or wait callback panics before physical drain, including while the finisher has detached its batch | The waiter requests stop and waits on the ticket's private condition variable. Only the physical owner (or the handle after confirmed join/no start) publishes completion; dispatch remains Uncertain, queued work remains NotDispatched, and the waiter cannot declare drain | `wake_failure_waits_for_physical_settlement_without_inventing_dispatch_evidence` |

## Alternatives considered

- Bulk sharing existing conversations misses future/empty targets and changes the meaning of shared access.
- A persistent bootstrap credential proxy gives the phone the wrong authority and prevents retirement of setup-only secrets.
- Inferring purpose from grants would make any credential that holds them a phone; the signed purpose and the remembered receiver say which phone this is.
- Copying purpose into a changed receiver schema creates a second authority and would require replacing or migrating existing approved receiver history. The canonical Auth consent, issued device proof and remembered receiver already retain the exact linkage.

## Consequences

The gateway must publish authenticated actual native discovery and support exact original-request recovery. Native preparation must be durable before mutation, and protected product must have a separate bounded physical child whose close drains before parent disposal. Active delegated access depends on current device/member/receiver authority, while the original bootstrap remains historical linkage after retirement. Current receiver epochs may advance beyond the original Pair receipt; historical equality cannot stand in for current progress. Completion requires a genuine signed enrollment, no-share creation, positive native empty projection, first Send/reply and current revocation/close proofs. No grants-only subset is a completed implementation.


## Current integration and verification boundaries

`phone.endpoint` returns the authenticated source and a numeric native
endpoint and public pin. Which address may be disclosed is the listener rows
of the lifecycle table. `phone.authorize` and `phone.status` consume the complete
original signed request through the canonical Auth ledger; original TLS recovery
uses the saved UUID/digest and actual device proof without restoring a PAKE
attempt. Mutating resume owns expiry and late receiver Pair/fence settlement;
read-only recovery never expires or issues.

The receiver policy fingerprint includes the Auth profile, purpose bundle and
all shared conversation-access schema/policy sources through one length-delimited
hash owner. The actual receiver journal advances its policy epoch before saved
progress is reused. Ordinary paired catalogue filtering retains its continuation;
a first-party candidate contradiction refuses the complete pass without a new
cursor or a disclosed denied ID.

Current development contracts are used directly. There are no schema aliases or
old-format fallback paths for this feature; any stale development data migration
must preserve existing chats and drafts and cannot manufacture authorization.
The server source/fixture proofs do not establish Apple package adoption or a
connected phone. Actual protected-product composition, positive fresh-empty
native projection and first Send/reply remain required before completion.
