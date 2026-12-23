---
id: "desktop-chat-rename-a-tab-and-inspect-conversation-details"
title: "rename a tab and inspect conversation details"
kind: "flow"
status: "mixed"
summary: "Renaming a panel tab changes its title in this window only. The
  gateway keeps its own title for the conversation, which the desktop window's
  chat-row Rename changes; a tab not renamed here follows it."
sourceRevision: "bac385db8a61944eaa2688bad43a686ec8e80f5d"
parent: "desktop-chat"
sources:
  - "src/panel/ui/app.tsx"
  - "src/conversation/ui/conversation-details.tsx"
  - "src/conversation/adapters/store/slice.ts"
  - "src/conversation/application/usecases/apply-view.ts"
  - "src/conversation/application/saved-tabs.ts"
  - "crates/nessa-session-view/src/domain/conversation_summary.rs"
  - "crates/nessa-conversation/src/application/service.rs"
  - "crates/nessa-conversation/src/application/service/reading/summaries.rs"
  - "crates/nessa-conversation/src/application/service/reading/views.rs"
  - "src/desktop/workspace/adapters/gateway/gateway-source.ts"
  - "verification/eval/desktop/stories/chat-rename.ts"
  - "crates/nessa-session-view/src/catalogue_metadata.rs"
  - "src/conversation/ui/conversation-details.test.tsx"
  - "src/conversation/adapters/store/slice.test.ts"
  - "src/conversation/application/usecases/apply-view.test.ts"
diagramLinks: {}
model:
  spec: tla/services/desktop/chat/rename-a-tab-and-inspect-conversation-details.tla
  config: tla/services/desktop/chat/rename-a-tab-and-inspect-conversation-details.cfg
modelCheck:
  sourceRevision: "bac385db8a61944eaa2688bad43a686ec8e80f5d"
  checker: tlc-1.7.4
  date: 2026-12-17T06:02:39.382Z
  config: tla/services/desktop/chat/rename-a-tab-and-inspect-conversation-details.cfg
  modelDigest: a635f10b070b1bcac784af67ee87286444a07f5668bcfcf927c01a8cf10dd8ee
  states: 1167
  held:
    - EditedTitleRetained
    - OtherTabUnchanged
    - EmptyNoRename
    - LocalRenameStaysLocal
    - MessageKeepsTitle
    - DerivedFollowsGateway
  broke: []
  unchecked: []
---
# rename a tab and inspect conversation details

Renaming a panel tab changes its title in this window. It does not rename the
gateway's conversation or change the agent's stored context. Blank names are
ignored.

The gateway keeps its own title for each conversation. The first message a
person sends titles it. `conversation.rename` replaces that title, and the
desktop window's **Rename** on a chat row sends it (CHATROW-002, checked by the
eval story `verification/eval/desktop/stories/chat-rename.ts`). A later
message never titles a conversation again, so a rename sticks. A conversation
nothing was said in is listed nowhere, and a rename leaves it so; one that an
agent's ask or reply listed before any message can be renamed while it has no
title.

A panel tab that was not renamed here follows the gateway's title, including a
rename made in the desktop window, the next time a view of the conversation
reaches the tab. A tab renamed here keeps its own title. The panel itself has
no gateway rename.

Local titles are limited to 120 JavaScript string units, so an emoji at the
boundary may be split. That is a documented concern requiring a rendering
check, not a reproduced failure here.

```mermaid
stateDiagram-v2
    state "Gateway-derived local title" as Derived
    state "Locally edited title" as Edited
    [*] --> Derived
    Derived --> Derived: Replacement view / take the gateway title (first message or conversation.rename)
    Derived --> Edited: Rename [trimmed title nonblank] / keep first 120 string units
    Edited --> Edited: Rename [trimmed title nonblank] / replace local title
    Edited --> Edited: Replacement view / preserve edited title, update runtime facts
    Derived --> Derived: Blank rename / ignore
    Edited --> Edited: Blank rename / ignore
    note right of Edited
        titleEdited belongs to this local tab.
        Browser snapshots preserve it with the server reference.
        The panel sends no conversation.rename.
    end note
```

## Further reading

[Source](../../../../../src/panel/ui/app.tsx) · [Related source](../../../../../src/conversation/ui/conversation-details.tsx) · [Gateway title](../../../../../crates/nessa-session-view/src/domain/conversation_summary.rs) · [Related tests](../../../../../src/conversation/ui/conversation-details.test.tsx) · [Desktop rename story](../../../../../verification/eval/desktop/stories/chat-rename.ts)

## Model coverage

Disposition: direct model. The bounded rule model section names this owner, its guarded transitions and the finite design checked. Pure value parsing and geometry stay with the linked source contracts. No claim is made that a checked design is an implementation proof.

The panel tab owner, the gateway's title rule (`ConversationSummary::after_message`, `after_renaming`) and `ConversationService::rename` were traced at `bac385db8a61944eaa2688bad43a686ec8e80f5d` (nessa-agent#2029). The desktop window's row rename and its optimistic row are owned by the desktop workspace and are not modelled here. No browser or application-test execution is claimed.

## Bounded rule model

The gateway's title rule is owned by `ConversationSummary` in nessa-session-view; the model holds it only as the input the panel tab reads. Two panel tabs, each on its own conversation, distinguish locally edited names from gateway titles. The gateway title of each conversation is none, the first message's, or a rename's. Renaming a tab targets its exact tab, marks the title as user-owned and leaves the gateway title alone (`LocalRenameStaysLocal`); later views cannot overwrite that choice (`EditedTitleRetained`). Empty trimmed names are refused. A message titles only an untitled conversation (`MessageKeepsTitle`), `conversation.rename` from another surface needs a listed conversation (one a person's message, or an agent's ask or reply, gave a summary), and a view reaching an unedited tab gives it the gateway's current title (`DerivedFollowsGateway`). The 120-character bound and detail-sheet fields are immutable projection/format contracts. Details show source evidence and do not authorize a tool or restart an agent. Tab restoration has its own identity model. The model checks design safety, not the implementation. It asserts no liveness and abstracts transport timing into nondeterministic completion order.

Negative controls in `scripts/state-docs/probes/desktop.mjs`: a view that overwrites an edited tab breaks `EditedTitleRetained`; a message that retitles breaks `MessageKeepsTitle`; a panel rename sent to the gateway breaks `LocalRenameStaysLocal`; an unedited tab that keeps its first title after a rename elsewhere breaks `DerivedFollowsGateway`.
