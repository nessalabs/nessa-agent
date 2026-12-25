---
id: gateway-issue-request
title: Open an issue once
kind: statechart
status: implemented
parent: gateway
summary: A request to open an issue names the issue and the chat started for it,
  so a request that is sent again finds both and makes neither twice.
sources:
  - docs/state/tla/services/gateway/IssueRequest.tla
  - crates/nessa-issues/src/domain/asked.rs
  - crates/nessa-gateway-work/src/issues/opening.rs
  - crates/nessa-gateway/src/product/issue_access.rs
  - design/features/gateway/managed-work.md
  - design/features/gateway/work-area.md
diagramLinks: {}
model:
  spec: tla/services/gateway/IssueRequest.tla
  config: tla/services/gateway/IssueRequest.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-25T03:05:11.613Z
  config: tla/services/gateway/IssueRequest.cfg
  modelDigest: 393835b1e9eb57b42b2e40ab4cc54f8137319985660ef903eaea61258c101be1
  states: 754
  held:
    - OneIssue
    - OneChat
    - ToldWhatIs
    - StoredIsFound
    - UnsureKeepsChat
    - NoDeadStart
    - NoDeadLead
  broke: []
  unchecked: []
---
# Open an issue once

A program that loses the answer to `issues.create` sends the request again. The
issue may be stored by then, or only the chat that is to lead it may be there.

```mermaid
stateDiagram-v2
    [*] --> Asked
    Asked --> Stored: no lead asked for, saved
    Asked --> ChatOpen: startLead, its chat is started
    ChatOpen --> Stored: saved
    ChatOpen --> ChatOpen: another try is still starting it / asks again
    ChatOpen --> ChatOpen: the save didn't tell its end / may have happened
    ChatOpen --> ChatGone: the store refuses the issue / refused
    Stored --> Stored: sent again / the same issue
    ChatOpen --> Stored: sent again, saved
    ChatGone --> ChatGone: sent again / session_not_started
```

- The issue's id is made from who asked, on whose board, and the request's id.
  The chat's id is made from the issue's. Nothing else is remembered to find them.
- What was asked is stored as a digest in the write that stores the issue. The
  same request with something else in it is refused `request_reused`.
- The stored issue is looked for before the parent, the named chat or the new
  chat, so a repeat is answered also when one of those is gone by then.
- A try that comes while another is still starting the chat asks again for up to
  20 seconds. When it still can't tell, the chat stays for the try after it.
- A chat that was taken away stays gone. The caller asks again under a new id.
- When one try is refused for good and takes the chat away just as another
  saves, the issue is left with a lead that is gone, and
  [the relay ends it](issue-lead-brief.md).

## Rules the model checks

| Rule | Meaning |
|---|---|
| `OneIssue` | However often it is sent, the request opens one issue. |
| `OneChat` | It starts one chat. |
| `ToldWhatIs` | Who is told of the issue finds it stored. |
| `StoredIsFound` | A try that comes when the issue is stored asks for no chat. |
| `UnsureKeepsChat` | A start or a save whose end isn't known leaves the chat for the next try. |
| `NoDeadStart` | No try goes on with a chat that was already gone. |
| `NoDeadLead` | A lead that is gone doesn't stay on the issue. |

The negative controls are in
[issue-request.mjs](../../../../scripts/state-docs/probes/issue-request.mjs).
