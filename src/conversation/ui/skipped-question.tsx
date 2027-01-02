import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { ChatMessageReceipt } from "@nessa-ui/react/chat-bubbles"
import type { Conversation } from "../model"
import { waitsForAnswer } from "../application/queries/waits-for-answer"
import { askAgain } from "../adapters/store/ask-again"
import { useConversationDispatch } from "../adapters/store/hooks"
import { offersAskAgain, skippedLine, type SkippedAsk } from "../model/skipped-ask"

const ASK_LABEL = { no: "Ask again", sent: "Asking again…", failed: "Try again" } as const

export function SkippedQuestion({
  skipped,
  turnId,
  conversation,
  newest,
  ownerAsked,
  reachable,
  agentName,
}: {
  skipped: SkippedAsk
  turnId: string | undefined
  conversation: Conversation
  newest: boolean
  ownerAsked: boolean
  reachable: boolean
  agentName: string
}) {
  const dispatch = useConversationDispatch()
  const [asking, setAsking] = useState<keyof typeof ASK_LABEL>("no")
  const line = skippedLine(
    {
      skipped,
      argumentsJson:
        conversation.remote?.tools.find(
          (tool) => tool.turnId === turnId && tool.toolId === skipped.toolId,
        )?.input ?? "",
    },
    agentName,
  )
  const offered = offersAskAgain({
    newest,
    waiting: (waitsForAnswer(conversation) ? 1 : 0) + (ownerAsked ? 1 : 0),
    reachable,
  })
  const ask = (turn: string) => {
    setAsking("sent")
    dispatch(askAgain(conversation.id, turn)).catch((error: unknown) => {
      console.error("[nessa] a missed question was not asked again", error)
      setAsking("failed")
    })
  }
  return (
    <span
      role="status"
      data-skipped-question=""
      className="flex min-h-[22px] max-w-full min-w-0 items-center gap-1 self-start"
    >
      <ChatMessageReceipt className="mt-0 min-w-0 truncate" title={line}>
        {line}
      </ChatMessageReceipt>
      {offered && turnId !== undefined ? (
        <>
          <span aria-hidden="true" className="nessa-text-2 text-muted-foreground">
            ·
          </span>
          <Button
            variant="plain"
            size="22"
            shape="pill"
            aria-disabled={asking === "sent"}
            className="shrink-0 text-foreground"
            onClick={() => {
              if (asking !== "sent") ask(turnId)
            }}
          >
            {ASK_LABEL[asking]}
          </Button>
        </>
      ) : null}
    </span>
  )
}
