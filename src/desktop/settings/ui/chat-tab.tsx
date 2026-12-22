import { Group } from "./settings-controls"
import { DecisionSettingsRows } from "./decision-settings-rows"
import { NessaReplyStyle } from "./nessa-reply-style"
import { useReplyStyleGateway } from "./settings-wiring"
import { Section } from "./settings-section"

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

export function ChatTab() {
  return (
    <>
      <Section id="decisions">
        <DecisionSettingsRows />
      </Section>
      <Section id="replies">
        <RepliesSection />
      </Section>
    </>
  )
}
