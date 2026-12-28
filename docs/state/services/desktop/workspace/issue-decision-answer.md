---
id: desktop-workspace-issue-decision-answer
title: Answer a decision inside an issue
kind: statechart
status: implemented
sourceRevision: "ccc31bdad17d461c19ea38dd2daca458f8ceda80"
parent: desktop-workspace
summary: A question a thread asks on an issue is answered right in the issue's
  timeline, through the same one answers holder as the Needs you viewer, so an
  ask never gets two answers from two places, a sent answer never hides a
  question the gateway says waits again, and the entry always ends up saying
  what the asking conversation's record says.
sources:
  - docs/state/tla/services/desktop/workspace/IssueDecisionAnswer.tla
  - src/desktop/workspace/model/decisions-viewer.ts
  - src/desktop/workspace/ui/decisions/decision-answers.tsx
  - src/desktop/workspace/ui/chrome/decisions-source.tsx
  - src/desktop/issues/model/question-entry.ts
  - src/desktop/issues/model/question-entry.property.test.ts
  - src/desktop/issues/ui/sections/question-entry.test.tsx
  - src/desktop/issues/ui/sections/question-entry.tsx
  - src/desktop/issues/ui/issue-detail.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/IssueDecisionAnswer.tla
  config: tla/services/desktop/workspace/IssueDecisionAnswer.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T19:47:45.839Z
  config: tla/services/desktop/workspace/IssueDecisionAnswer.cfg
  modelDigest: 1852c01c2dfaa9b824224e3088352f03270087a1c3ea51836722340ea2b4272c
  states: 1258
  held:
    - AtMostOneAnswer
    - NoStaleAnswer
    - TimelineIsAView
  broke: []
  unchecked: []
---
# Answer a decision inside an issue

When a thread working on an issue asks its owner a question (`ask_owner`), the
question lands on the issue's timeline as a comment marked Question, carrying
the decision that holds it (`IssueEntry.decision`: the asking conversation and
its ask id). The comment shows how the question stands:

- **Waiting, small enough to answer here** (the viewer's `fitsInline`: at most
  four choices, labels of at most 40 bytes, consequences of at most 120, and
  nothing to compare them on but what each does): the choices as radio rows
  with what each does and the suggested one marked, "Something else? Write it
  below." and Send.
- **Waiting, too large**: the question, "N choices · Agent suggests X" and
  Open decision, which opens the Needs you viewer on it.
- **Decided**: "Decided **label** · when", or "Picked for you" when auto-pick
  answered it.
- **Replaced**: "Asked again in the chat".
- **Gone from the 100 decisions a conversation keeps**: "This question is no
  longer kept".
- **Waiting by the record while the window's list does not show it yet**:
  "Waits on you in the chat" with Open chat.

"Something else? Write it below." binds the issue's comment box to that ask:
it says "Answering Agent in your own words", Send answers the ask with the
person's words, and Cancel or Escape lets it go back to a comment, with any
comment the person had typed still in it. Picking a
choice takes the answer back from the box. A plain comment is never an answer.

## Who owns what

- **The decision** belongs to the asking conversation. Its record
  (`sessions.listDecisions`) says waiting, decided (with the choice or the
  person's words, and whether auto-pick sent it) or replaced. The issue's
  entry only points at it; nothing about the answer is written to the issue.
- **What waits** is the gateway's chat list (`SessionSummary.ask`). The
  window's copy lags it, and can skip changes that come close together.
- **What the person picked, which answers are going, and which asks were
  answered here** belong to the window's one answers holder
  (`DecisionAnswersProvider`, running the viewer reducer). The issue entry,
  per-chat dialog and Needs you viewer share it, so a pick shows in each and at
  most one answer goes to a chat at a time.
- **Which ask the comment box answers** is the issue page's, and only while
  the ask still waits and its draft is the person's own words.

```mermaid
stateDiagram-v2
    [*] --> Reading
    Reading --> Open: the list shows the ask
    Reading --> Settled: the record says decided or replaced
    Reading --> Forgotten: the record no longer has it
    Open --> Sending: Send, admitted by the holder
    Sending --> Checking: message accepted or seen in transcript
    Checking --> Held: matching manual decision and list still shows the ask
    Checking --> Settled: matching manual decision and list dropped it
    Checking --> Unsure: decision unconfirmed
    Sending --> Stale: original ask gone before submission or gateway refuses stale ask
    Sending --> Open: refused, Send again
    Sending --> Unsure: admission unknown
    Unsure --> Checking: accepted transcript retires the unconfirmed answer
    Unsure --> Unsure: ask disappears without confirmation
    Held --> Settled: the list drops the ask
    Settled --> Open: an auto-pick is taken back
    Open --> Settled: answered elsewhere or auto-picked
```

## The rules

1. **One answer per ask, from any place.** The entry and the viewer send only
   what the holder admits, and the holder admits one answer to a chat at a
   time. A confirmed answer is held so no place offers it again
   while the window's list still shows it.
2. **Only what the list shows waiting is sent.** The send names the ask the
   window's list shows. The record read is never the reason to send: it can be
   older than the list.
3. **The conversation confirms the answer.** After message delivery the
   holder reads the original ask's decision. A concurrent dialog refresh
   updates the visible list independently. Only a matching manual answer
   can be held, and only while the list still shows the ask. An unconfirmed
   answer blocks another send from the window for this ask.
4. **The entry is a view.** It is worked out on each render from the list,
   the holder and the record (`questionView`), never stored. The issue's
   Activity shows "You decided X" (or "Auto-pick picked X") at the answer's
   time from the same view (`decidedRows`), so the row and the entry can
   never disagree, and nothing is written to the issue.

The [shared answer flow](needs-you-viewer.md) keeps the ask ID through
queueing and Retry. The gateway refuses a reply to a replaced question.
The issue entry shows the replacement from the conversation record.

```mermaid
sequenceDiagram
    participant P as Person
    participant E as Issue entry
    participant H as Answers holder
    participant G as Gateway
    participant R as Decisions record
    P->>E: pick Yes, Send
    E->>H: send a1 in chat c
    H->>H: admit, one flight for c
    H->>G: message in c Yes for a1
    G-->>H: message accepted
    H->>R: read c's decisions again
    R-->>H: a1 decided manually with Yes
    H->>H: hold a1 while the list shows it
    G-)E: c asks nothing, the list drops a1
    E->>E: Decided Yes, from the record
```

## Bounded rule model

The model follows one chat that asks twice (the second ask replaces the first
while it waits) and one auto-pick that can be taken back. The issue entry and
the viewer send through the one holder, so the model has one sender. The gateway's
record, the chat's list row and the window's copy of it are separate; the copy
catches up later and can skip changes. Row versions are kept only as the
equalities the window can see, including a taken-back pick that puts the row
back exactly as it was. A message reaches the gateway, then its reply comes
back: sent, unknown in its worst case (it arrived), or refused (it never
left). Reads of the chat's decisions start when the list shows a new row, when
the question first lands on the issue, and after a sent answer.

It checks that no ask gets two of the window's messages while it waits once
(`AtMostOneAnswer`), that a send only goes for the ask the window's list shows
(`NoStaleAnswer`), and that once the window has caught up the entry says what
the record says for every question asked (`TimelineIsAView`).

The negative controls are in
[issues-desktop.mjs](../../../../../scripts/state-docs/probes/issues-desktop.mjs):
no hold after a sent answer, holding forever, holding an ask the list already
dropped, sending from the record instead of the list, preferring the record to
the list, and sending again an answer whose fate is unknown. A holder per place
grows past the checker's state budget, so the property test is that control:
it shows two holders both admitting one ask. The property test
[question-entry.property.test.ts](../../../../../src/desktop/issues/model/question-entry.property.test.ts)
replays the same world against the real reducer and `questionView`.

The existing model leaves out the gateway's exact ask check and the ordering
of the confirmation read before the hold. The tests for #2268
exercise these boundaries in the shared viewer and issue entry tests. The
model also omits out-of-order reads ([decision reads](decision-reads.md) owns them),
chat renames during a send, keys and drawing.

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled
owner slice and finite abstraction.

Excluded: All exclusions stated in the owning Bounded rule model section
remain outside verification.

Source review scope: the answers holder, the viewer reducer's hold, the
decisions reads' read-now, and the issue question entry.
A model result establishes bounded design safety only. Browser appearance and
interaction are checked by the desktop browser check and the stress suite.
