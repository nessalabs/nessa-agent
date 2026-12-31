import { useState } from "react"
import { Group } from "./settings-controls"
import { DecisionSettingsRows } from "./decision-settings-rows"
import { NessaReplyStyle } from "./nessa-reply-style"
import { useReplyStyleGateway } from "./settings-wiring"
import { useDecisionValues } from "./environment-context"
import { ConnectNote } from "./connect-note"
import { Section } from "./settings-section"
import { WorktreeListRows } from "./worktree-list-rows"
import { WorktreeSetupRows } from "./worktree-setup-rows"
import { WorktreeSettingsRows } from "./worktree-settings-rows"

function RepliesSection() {
  const replyStyle = useReplyStyleGateway()
  return (
    <Group title="Replies">
      <div data-setting="reply-style" data-disabled={!replyStyle || undefined}>
        <NessaReplyStyle />
      </div>
    </Group>
  )
}

function WorktreesSection() {
  const [changes, setChanges] = useState(0)
  return (
    <>
      <WorktreeSettingsRows onChanged={() => setChanges((count) => count + 1)} />
      <WorktreeSetupRows />
      <WorktreeListRows asOf={changes} />
    </>
  )
}

export function ChatTab() {
  const decisions = useDecisionValues()
  const replies = useReplyStyleGateway()
  return (
    <>
      {decisions || replies ? null : <ConnectNote />}
      <Section id="decisions">
        <DecisionSettingsRows />
      </Section>
      <Section id="replies">
        <RepliesSection />
      </Section>
      <Section id="worktrees">
        <WorktreesSection />
      </Section>
    </>
  )
}
