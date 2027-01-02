import { DiffCounts } from "@nessa-ui/react/diff-file"
import { openView } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectAtWork } from "../../adapters/store/selectors"
import { turnWith, type ChangedTurn } from "../../model/changed-turns"
import { turnIdsOf } from "../../model/message-turn"
import type { TurnMessage } from "../../model/transcript"
import { useChangedTurns, useStandingTurn } from "../chrome/changed-turns-source"
import { filesWords } from "./work-words"
import "./turn-count.css"

export function useTurnOf(
  sessionId: string,
  message: TurnMessage | null,
): ChangedTurn | null {
  const turns = useChangedTurns(sessionId)
  const turn = message ? turnWith(turns, turnIdsOf(message)) : undefined
  return turn?.changed && turn.changed.files > 0 ? turn : null
}

export function TurnCount({
  sessionId,
  turn,
  under = false,
}: {
  sessionId: string
  turn: ChangedTurn
  under?: boolean
}) {
  const standing = useStandingTurn(sessionId)
  const isWorking = useWorkspaceSelector((state) => selectAtWork(state, sessionId))
  const dispatch = useWorkspaceDispatch()
  const { turnId, changed } = turn
  const isOnCard = !isWorking && standing?.turn.turnId === turnId
  if (!changed || isOnCard) return null
  return (
    <button
      type="button"
      className={under ? "workspace-turn-count" : "workspace-turn-count nessa-text-2"}
      data-turn-changed={turnId}
      data-under={under || undefined}
      title="See what this turn changed"
      onClick={() => dispatch(openView({ kind: "changes", sessionId, turnId }))}
    >
      {filesWords(changed.files)}
      <DiffCounts additions={changed.additions} deletions={changed.deletions} />
    </button>
  )
}
