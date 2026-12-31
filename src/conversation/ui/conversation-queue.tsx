import { executionTargets } from "@nessa/client/internal"
import {
  Sheet,
  SheetHandle,
  SheetHeader,
  SheetTitle,
  SheetExpand,
  SheetAction,
  SheetBody,
} from "@nessa-ui/react/sheet"
import { ComposerQueue, ComposerQueueItem } from "@nessa-ui/react/composer-queue"
import {
  isSaid,
  messageLabel,
  quotedMessageLine,
  saidInOrder,
  type Conversation,
} from "../model"
import { useConversationDispatch } from "../adapters/store/hooks"
import { controlConversation } from "../adapters/store/slice"

function writtenBy(turn: { agent?: unknown; plugin?: string }): string {
  if (turn.agent) return "Agent: "
  return turn.plugin === undefined ? "" : "Plugin: "
}

export function ConversationQueue({
  conversation,
  gatewayAvailable,
  onClose,
  onReturnFocus,
}: {
  conversation: Conversation
  gatewayAvailable: boolean
  onClose: () => void
  onReturnFocus: () => void
}) {
  const dispatch = useConversationDispatch()
  const queue = conversation.remote?.pending ?? []
  const waiting = queue.filter(isSaid)
  if (!waiting.length) return null
  return (
    <Sheet
      className="nessa-detail-sheet"
      label="Queued messages"
      onClose={onClose}
      onReturnFocus={onReturnFocus}
    >
      <SheetHandle />
      <SheetHeader>
        <SheetExpand />
        <SheetTitle>Queued</SheetTitle>
        <SheetAction>Done</SheetAction>
      </SheetHeader>
      <SheetBody>
        <ComposerQueue
          appearance="plain"
          itemIds={waiting.map((turn) => turn.turnId)}
          onReorder={(executionIds) => {
            if (
              !gatewayAvailable ||
              conversation.controlPending ||
              !conversation.remote?.queueComplete
            )
              return
            void dispatch(
              controlConversation({
                id: conversation.id,
                control: {
                  kind: "reorder",
                  executionIds: saidInOrder(queue, executionIds),
                },
              }),
            )
          }}
        >
          {waiting.map((turn) => (
            <ComposerQueueItem
              key={turn.turnId}
              id={turn.turnId}
              itemLabel={`${writtenBy(turn)}${messageLabel(quotedMessageLine(turn.text), turn.attachments.length)}`}
              showHandle={
                gatewayAvailable &&
                !conversation.controlPending &&
                !!conversation.remote?.queueComplete
              }
              onPromote={
                !gatewayAvailable ||
                conversation.controlPending ||
                !conversation.remote?.queueComplete
                  ? undefined
                  : () => {
                      const peers = waiting.filter((item) => item.turnId !== turn.turnId)
                      const ordered =
                        turn.mode === "steering"
                          ? [turn, ...peers]
                          : [
                              ...peers.filter((item) => item.mode === "steering"),
                              turn,
                              ...peers.filter((item) => item.mode !== "steering"),
                            ]
                      void dispatch(
                        controlConversation({
                          id: conversation.id,
                          control: {
                            kind: "reorder",
                            executionIds: saidInOrder(
                              queue,
                              ordered.map((item) => item.turnId),
                            ),
                          },
                        }),
                      )
                    }
              }
              onRemove={
                !gatewayAvailable || conversation.controlPending
                  ? undefined
                  : () => {
                      const target = conversation.serverConversationId
                        ? executionTargets({
                            sessionId: conversation.serverConversationId,
                            messages: [],
                            pending: conversation.remote?.pending ?? [],
                          }).find((target) => target.turnId === turn.turnId)
                        : undefined
                      if (!target) return
                      void dispatch(
                        controlConversation({
                          id: conversation.id,
                          control: { kind: "remove", target },
                        }),
                      )
                    }
              }
            >
              <span>
                {writtenBy(turn)}
                {messageLabel(quotedMessageLine(turn.text), turn.attachments.length)}
                {turn.mode === "steering" && (
                  <span className="block text-xs text-muted-foreground">Steering</span>
                )}
              </span>
            </ComposerQueueItem>
          ))}
        </ComposerQueue>
      </SheetBody>
    </Sheet>
  )
}
