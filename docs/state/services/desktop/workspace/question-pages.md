---
id: desktop-workspace-question-pages
title: Answer an agent's own question page by page
kind: statechart
status: implemented
parent: desktop-workspace
summary: A question an agent asked with its own question tool shows one page per
  thing it asks; each page is decided on its own, the answer to the whole
  question goes once every page is decided, and a decided page never counts for
  a question that replaced it.
sources:
  - docs/state/tla/services/desktop/workspace/QuestionPages.tla
  - src/desktop/workspace/model/decisions-viewer.ts
  - src/desktop/workspace/model/waiting-decisions.ts
  - src/desktop/workspace/ui/decisions/decision-answers.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/QuestionPages.tla
  config: tla/services/desktop/workspace/QuestionPages.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T09:45:40.773Z
  config: tla/services/desktop/workspace/QuestionPages.cfg
  modelDigest: 23b287a2a800fb6103623878acf52334ec616982b66497238e0e264d250b764f
  states: 513
  held:
    - WholeAnswer
    - AnsweredOnce
  broke: []
  unchecked: []
---
# Answer an agent's own question page by page

Agents are asked to use `ask_owner` when the person has to choose. Some still
ask with their own question tool (Claude's AskUserQuestion, an ACP form), and
one such question can ask several things at once: where the notes land, when
they ship, who hears. The chat shows it as one card, "Sonnet is asking you 3
questions", and Answer opens the Needs you viewer on it.

In the viewer each thing asked is its own page, with its own choices. Decide
on a page keeps that pick and moves on; the page then says "You decided …"
with Change. When the last page is decided, the answer to the whole question
goes in one call (`conversation.answerQuestion`), the same answer the inline
form used to send. Skip on the chat card declines the whole question.

## Who owns what

- **Which question waits** is the gateway's: the chat's list row names it
  (`SessionSummary.questions`), the same entries its view lists. What each
  asks is read with `conversation.questionReview` and offered only once read.
  The read is one per question however many places list it: the chat's view
  and the list row share it, so the chat card and Needs you show and answer
  the same question at the same moment.
- **Which pages are decided, and the answer going** are the viewer's, in the
  reducer it shares with ask_owner decisions (`decisions-viewer.ts`). Decided
  pages are kept under the question's own key, so a new question starts with
  nothing decided, and they are let go once the list stops naming it.

```mermaid
stateDiagram-v2
    [*] --> Open
    Open --> Open: decide a page, change a page
    Open --> Sending: the last page decided, nothing going to the chat
    Open --> Sending: Skip, nothing going to the chat
    Sending --> Answered: sent
    Sending --> Open: refused
    Sending --> Unsure: unknown
    Unsure --> [*]: never sent again
    Answered --> [*]
    Open --> [*]: the question was replaced or left
```

## The rules

1. **An answer goes whole.** Nothing is sent until every page of the
   question is decided, and no page can be changed while the answer is going.
   Skip is the one exception: it declines the whole question and carries no
   picks, whatever was decided.
2. **A question is answered once.** A sent answer marks the question decided
   at once; an answer that may have arrived is never sent again.
3. **Decided pages belong to their question.** They are kept under its key and
   let go once the list stops naming it, unless its answer is going.
4. **Only Change undoes a decided page.** Deciding a page that is already
   decided does nothing. A page the agent does not require can be decided
   with nothing picked ("Leave it"): it counts as decided, reads "Left
   unanswered", and the answer leaves that field out. A required page needs a
   pick. Which answers a field and a whole question take is the shared
   question rule's (`src/conversation/model/questions.ts`), the same one the
   transcript form uses: so the last page cannot be left unanswered when every
   other page was, and Skip is the way to answer nothing. The model treats
   every kind of decided page alike; which picks a page accepts is checked by
   the property test.

## Bounded rule model

The model follows one chat whose agent asks a two-page question and then
replaces it with another, two questions in all; it can also stop waiting at any
moment. The window's list lags the gateway. The person decides and changes
pages, sends or skips; an outcome comes back later as sent, refused or unknown, an
unknown one checked in its worst case, where the answer did arrive. It checks
that an answer only goes whole (`WholeAnswer`) and that no question gets two
answers (`AnsweredOnce`). Its negative controls send before every page is
decided, let Change take a page back while the answer goes, let go of a going
answer's pages when the list moves, keep offering an answered question, skip
after an answer may have arrived, and send again after an unknown outcome.

The reducer is checked against the same rules by a property test that plays
this world at random (`src/desktop/workspace/model/question-pages.test.ts`):
each send is checked whole and unchanged while it goes, and no question is
answered twice. Dropping the whole check, or letting Change act while the
answer goes, makes it fail.
