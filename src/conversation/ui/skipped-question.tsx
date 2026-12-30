import { Button } from "@nessa-ui/react/button"
import { ChatMessageReceipt } from "@nessa-ui/react/chat-bubbles"
import type { Conversation } from "../model"
import {
  askAgainWords,
  offersAskAgain,
  skippedLine,
  type MissedCall,
  type SkippedAsk,
} from "../model/skipped-ask"

export function SkippedQuestion({
  skipped,
  turnId,
  conversation,
  missed,
  ownerAsked,
  reachable,
  agentName,
  onAskAgain,
}: {
  skipped: SkippedAsk
  turnId: string | undefined
  conversation: Conversation
  missed: readonly SkippedAsk[] | undefined
  ownerAsked: boolean
  reachable: boolean
  agentName: string
  onAskAgain: ((words: string) => void) | undefined
}) {
  const remote = conversation.remote
  const called = (ask: SkippedAsk): MissedCall => ({
    skipped: ask,
    argumentsJson:
      remote?.tools.find((tool) => tool.turnId === turnId && tool.toolId === ask.toolId)
        ?.input ?? "",
  })
  const line = skippedLine(called(skipped), agentName)
  const offered = offersAskAgain({
    newest: missed !== undefined,
    waiting: remote
      ? remote.permissions.length +
        remote.reviewsWaiting.length +
        remote.questions.length +
        remote.questionsWaiting.length +
        (ownerAsked ? 1 : 0)
      : 0,
    reachable,
  })
  return (
    <span
      role="status"
      data-skipped-question=""
      className="flex min-h-[22px] max-w-full min-w-0 items-center gap-1 self-start"
    >
      <ChatMessageReceipt className="mt-0 min-w-0 truncate" title={line}>
        {line}
      </ChatMessageReceipt>
      {offered && missed && onAskAgain ? (
        <>
          <span aria-hidden="true" className="nessa-text-2 text-muted-foreground">
            ·
          </span>
          <Button
            variant="plain"
            size="22"
            shape="pill"
            className="shrink-0 text-foreground"
            onClick={() => onAskAgain(askAgainWords(missed.map(called), agentName))}
          >
            Ask again
          </Button>
        </>
      ) : null}
    </span>
  )
}
