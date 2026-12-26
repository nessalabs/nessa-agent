---
id: "gateway-directory-grants"
title: "Let a remote agent use one folder on this computer"
kind: "operation"
status: "implemented"
summary: "The owner grants a paired peer one folder. This computer checks and
  records calls the harness submits before they run. Writes require the owner’s
  approval. Commands require an enforced sandbox."
parent: "gateway"
sourceRevision: "1acfece9c01b5939d8b3d67bcf916680d7fb8a4c"
sources:
  - "crates/nessa-conversation/src/domain/directory_grants.rs"
  - "crates/nessa-conversation/src/application/directory_grants.rs"
  - "crates/nessa-conversation-stores/src/infrastructure/directory_policy/cedar/mod.rs"
  - "crates/nessa-conversation-stores/src/infrastructure/directory_policy/cedar/policy\
    .cedar"
  - "crates/nessa-conversation/src/application/drive_tools.rs"
  - "crates/nessa-conversation/src/application/app_reviews.rs"
  - "crates/nessa-conversation-stores/src/infrastructure/directory_files.rs"
  - "crates/nessa-conversation/src/application/service/tools/directory_tools.rs"
  - "crates/nessa-gateway-people/src/folders/mod.rs"
diagramLinks: {}
model:
  spec: tla/services/gateway/DirectoryGrant.tla
  config: tla/services/gateway/DirectoryGrant.cfg
  steps:
    Init: The subject has never held a directory grant.
    Share: The owner grants the subject one folder, under the write guard, and stops
      a turn its harness cannot hold to it.
    Revoke: The owner takes the grant back; the subject's row stays, revoked.
    SinkDown: The decision log cannot be written.
    SinkUp: The decision log can be written again.
    Flush: A decision record kept while the log was down is written.
    Admit: A turn of the subject is admitted, on a harness that keeps a folder grant
      once it holds or held one.
    Unasked: A turn whose harness runs commands unasked runs one.
    EndTurn: The subject's turn ends.
    Start: An asked call of the subject's turn starts.
    OwnerAllows: The laptop's owner allows a write's review.
    PeerAllows: Someone other than the owner allows it; Cedar does not count that allow.
    NoAnswer: The review is denied, expires or is withdrawn.
    Decide: Take the read guard, ask Cedar, record the decision.
    Swap: A path component is swapped for a symlink.
    Act: Open through the held handle and act, or refuse a late leave.
    Refuse: A denied call ends with no effect.
modelCheck:
  sourceRevision: "7d28b848dcc7dd71d8e3fc0710f61734f2fe8d5b"
  checker: tlc-1.7.4
  date: 2026-12-02T20:13:29.033Z
  config: tla/services/gateway/DirectoryGrant.cfg
  modelDigest: 4a24fd3dbc5e806652aaa1259de601df79a0231462ffaa4c9f7d3e09c8d36820
  states: 840
  held:
    - TypeOK
    - RevokedStaysConstrained
    - EffectRecorded
    - FileEffectUnderLiveGrant
    - WriteApprovedByOwner
    - EffectInside
    - NoExecOrNativeWhenConstrained
    - NoUnaskedWhenConstrained
  broke: []
  unchecked: []
---
# Let a remote agent use one folder on this computer

A paired peer that drives a chat on this computer can be given one folder here: a directory grant. The grant is a row in this computer's grant store, keyed by the peer's receiver, naming the folder's environment and canonical path, its capabilities (`read`, `write`, `exec`) and an ordered list of command rules. Through `folderGrants.set`, the owner can grant read and write. The gateway stores an empty command-rule list for these shares. Cedar decides each operation that reaches the folder gate, which requires a recorded allow before it acts.

A subject is one of three things: it never held a directory grant, it holds a live one, or it held one that was revoked. A revoked subject keeps its row, so it never goes back to being unconstrained.

A project can hold folders too: [linked folders](linked-folder.md), which its chats use from a box. Those are subjects of the kind `project`, one for each folder, with `read` and `write`. A write there needs no review of its own (`directory.write.linked`), since the person allowed the folder for the project. The rest of this page is about paired peers.

## Current behavior

~~~mermaid card=lifecycle
stateDiagram-v2
    [*] --> Unconstrained
    Unconstrained --> Live: owner shares a folder
    Live --> Live: owner changes it
    Live --> Revoked: owner revokes
    Revoked --> Live: owner shares again
~~~

| Call in a constrained turn | What happens |
| --- | --- |
| Nessa `directory_read` / `directory_list` | Walked from a handle on the granted folder, no-follow, one component at a time. Cedar allows it only inside a live grant with `read`. Answers come in pages that each fit one tool answer (`offset` / `after`); each page is its own decided, recorded read. |
| Nessa `directory_write` | A review is shown in the chat with the path, size and start of the content. How it ended (allowed, denied, expired, withdrawn) and who answered are facts given to Cedar and kept in the decision record; Cedar allows the write only inside a live grant with `write` and an allow from this computer's owner. The file is opened through the parent's handle, no-follow. |
| A command (`Bash`, Codex `shell`, `exec_command`, a Codex MCP envelope) | Parsed to a literal argv where it can be. Cedar refuses it: `exec` needs an enforced sandbox boundary, which no host has yet. |
| Any native file or search tool (`Read`, `Write`, `Edit`, `Grep`, `apply_patch`, …) and any other tool | Refused by Cedar. The harness cannot be bounded to the folder. |

Every one of these goes through `decide_and_audit`: it takes the subject's read guard, asks Cedar, and writes the decision record before returning. Share and revoke take the write guard, so a revoke can never land between a decision and its effect. If the log cannot take a record, the call is refused. The gateway holds up to 256 unwritten records in memory and retries them oldest first on later calls. At capacity it drops the oldest. A file swapped for a symlink after the walk is refused at the open, and a folder on the path moved out of the granted folder after the walk is refused when the effect runs: the held parent must still be the one the folder's path reaches. Both refusals are decided and recorded too.

A subject that never held a directory grant is unchanged: its turns keep today's Drive checks. For a constrained subject the directory tools are not also put to the Drive tool preset: the folder grant is what decides them. Only a Claude turn is admitted under a folder grant: Codex runs commands in its own sandbox without asking, so a constrained subject's turn on Codex, or on any other harness, is refused `drive_policy_unenforceable` before it starts. Claude in Ask mode can still read some files without asking; such a call is outside this gate, and it is recorded as refused after the turn, not prevented.

The owner shares, revokes and lists with `folderGrants.set`, `folderGrants.revoke` and `folderGrants.list` (sharing.manage). A list includes live and revoked grants. Start with `{}`. When a page includes `next`, send that value as `after` to read the next page. The last page omits `next`. Each request checks the caller again and reads the current grants, so a grant added before an already returned cursor appears on a fresh listing. Whether the caller may is decided by the same Cedar policy and recorded: never from a paired session, and a share or revoke only for the caller's own pairing. After saving a share, the gateway asks each open conversation of that receiver whose agent cannot keep the grant to stop under its submission lock. A stop failure is logged. The share result acknowledges the saved revision. A revoke that found nothing is kept with its request id, so its retry after a later share answers the same and revokes nothing. Share names a credential, and the grant's subject is that credential's paired receiver, the same id a turn it starts here carries. Share needs the pairing active; revoke does not, so a grant can be taken back from a pairing that already ended.

## Model coverage

The model follows one subject, its turn, and one call at a time through share, revoke, a review, the decision, a swapped path and the effect, with the decision log going down and up. A turn is on a harness that asks before every command (Claude) or one that runs commands unasked (Codex). Deadlock checking is off so a run may end after its last event. The model assumes a share stops an incompatible turn. The filesystem walk, policy text, failed stop attempts and reads of the grant list are outside its scope.

| Invariant | Holds that |
| --- | --- |
| `RevokedStaysConstrained` | Once a subject held a directory grant it is never treated as one that never did. |
| `EffectRecorded` | Every effect was allowed by a decision that was recorded first. |
| `FileEffectUnderLiveGrant` | A directory read or write happens only under a live grant. |
| `WriteApprovedByOwner` | A remote write happens only after this computer's owner allowed it. |
| `EffectInside` | What is read or written is inside the folder when it is opened. |
| `NoExecOrNativeWhenConstrained` | A constrained subject never runs a command or a native harness tool. |
| `NoUnaskedWhenConstrained` | No command runs unasked while the subject holds or held a grant: a share stops such a turn, and none is admitted after. |

Negative controls (`scripts/state-docs/probes/directory-grants.mjs`) each break the expected rule:

- treat a revoked subject as one that never held a grant
- count any answer to the write review as approval, a peer's among them
- act on a decision whose record could not be written
- decide without the read guard, so a revoke lands before the effect
- open by the walked path instead of the held handle
- admit `exec` without a sandbox boundary
- share without stopping a turn whose harness runs commands unasked
- admit any harness once the subject holds a grant
