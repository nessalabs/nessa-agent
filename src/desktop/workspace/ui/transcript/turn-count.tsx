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

export function useEarlierTurn(
  sessionId: string,
  message: TurnMessage | null,
): ChangedTurn | null {
  const turns = useChangedTurns(sessionId)
  const standing = useStandingTurn(sessionId)
  const isWorking = useWorkspaceSelector((state) => selectAtWork(state, sessionId))
  if (!message) return null
  const turn = turnWith(turns, turnIdsOf(message))
  if (!turn?.changed || turn.changed.files === 0) return null
  const onCard = !isWorking && standing?.turn.turnId === turn.turnId
  return onCard ? null : turn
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
  const dispatch = useWorkspaceDispatch()
  const { turnId, changed } = turn
  if (!changed) return null
  return (
    <button
      type="button"
      className="workspace-turn-count"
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
