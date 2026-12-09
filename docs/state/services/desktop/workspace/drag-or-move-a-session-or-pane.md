---
id: "desktop-workspace-drag-or-move-a-session-or-pane"
title: "drag or move a session or pane"
kind: "statechart"
status: "implemented"
summary: "Dragging a session previews where it will open."
sourceRevision: "3f78bdd3ef4b636bba4d214254af7f948296a0ae"
parent: "desktop-workspace"
sources:
  - "src/desktop/workspace/adapters/dom/split-panes-drag.ts"
  - "src/desktop/split-panes/adapters/dom/drag.ts"
  - "src/desktop/split-panes/model/drag.ts"
  - "src/desktop/split-panes/model/drop.ts"
  - "src/desktop/workspace/adapters/store/commands.ts"
  - "src/desktop/workspace/adapters/store/pane-commands.ts"
  - "src/desktop/split-panes/adapters/dom/drag.test.tsx"
  - "src/desktop/workspace/adapters/dom/split-panes-drag.test.tsx"
  - "src/desktop/split-panes/model/drop.test.ts"
  - "verification/eval/desktop/stories/pane-drag.ts"
diagramLinks: {}
---

# drag or move a session or pane

Dragging a session previews where it will open. Dragging a pane previews where its content will move. Releasing uses the target already shown. A change to the source layout or available room cancels the drag instead of choosing a different drop at release.

Dropping in the middle swaps content; dropping at a supported edge splits a pane. Side columns are not pane drop targets. Keyboard moves use the same layout rules as dragging.

The workspace carries a compact title card while live chats share the flat window ground. Cancelling or dropping the card does not acquire or restore full-pane preview material. A full-pane preview restores only the material it held.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Pressed: Primary press
    Pressed --> Pressed: ready / make preview
    Pressed --> Carrying: move [preview made and distance at least 4px]
    Pressed --> Idle: release or Escape or lost or changed
    Carrying --> Carrying: move or still / update aim
    Carrying --> Dropping: release [shown target and in reach] / commit admissible drop
    Carrying --> CancellingHome: release [no shown target] or Escape or lost
    Carrying --> CancellingNow: changed layout or room or modal ownership
    Dropping --> Idle: owned flight and preview release finish / cleanup
    CancellingHome --> CancellingNow: room or view changes / release retained copy
    CancellingHome --> Idle: owned flight lands / discard preview
    CancellingNow --> Idle: owned copy released / discard preview at once
    note right of Carrying
        Projection of stepDrag's typed phases.
        Commit uses the preview the person saw.
        Source/layout changes end the drag.
    end note
```

## Source review scope

The recorded revision covers drag admission, displayed-target commitment, layout cancellation and material release after the flat-window current-main integration. The compact release verifier aims inside the displayed swap zone rather than at its rounding-sensitive boundary; it retains the same motion, material and cleanup assertions. The model's phases and the workspace's compact-card composition were traced with their owning regression controls. This checkpoint records source review; it does not certify browser appearance, native glass or the failed performance budget. Other state pages retain their own checkpoints.

## Further reading

[Source](../../../../../src/desktop/workspace/adapters/dom/split-panes-drag.ts) · [Related source](../../../../../src/desktop/split-panes/adapters/dom/drag.ts) · [Related tests](../../../../../src/desktop/split-panes/adapters/dom/drag.test.tsx)

[Material resource ownership](../../../../design/pane-frame-budget.md)

## Model coverage

Disposition: shared owner model. The same pane owner admits unique content and selects focus. [desktop-workspace-open-split-resize-and-close-panes](open-split-resize-and-close-panes.md)

Excluded: Pointer geometry, drop previews, column limits and move/swap interleavings are outside the two-pane bound.

Source review scope: owner entry points and relevant regression declarations were inventoried against frozen source `77a6b620af4d94b234294f6d273fd74b3dfb44c7`. Existing source checkpoints are retained where this was a partial review. A model result establishes bounded design safety only. Browser appearance and interaction were not checked.
