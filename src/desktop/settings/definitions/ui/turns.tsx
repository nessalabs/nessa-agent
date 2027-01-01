import { useCallback, useContext, useState } from "react"
import type { DefinitionTurn, DefinitionTurnOutcome } from "@nessa/client/internal"
import { Button } from "@nessa-ui/react/button"
import { useClock } from "../../../../clock"
import { ago } from "../../../model/when"
import { ReadFailure } from "../../../teams/ui/read-failure"
import { useTeamRead } from "../../../teams/ui/use-team-read"
import { LOCAL_GATEWAY_ID, useActiveWorkspace } from "../../../workspace"
import { openSession } from "../../../workspace/adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../../workspace/adapters/store/hooks"
import { qualifyEntityId } from "../../../workspace/model/gateway-id"
import { LeaveSettings } from "../../ui/settings-wiring"
import { duration } from "../model/compare"
import { refKey, type Saved } from "../model/definition"
import { useSaved } from "./definitions-context"

const outcomes: Readonly<Record<DefinitionTurnOutcome, string>> = {
  finished: "Finished",
  failed: "Failed",
  stopped: "Stopped",
}

function Turn({ turn, item }: { turn: DefinitionTurn; item: Saved }) {
  const now = useClock()
  const leave = useContext(LeaveSettings)
  const dispatch = useWorkspaceDispatch()
  const gateway = useActiveWorkspace()?.activeWorkspaceId ?? LOCAL_GATEWAY_ID
  const sessionId = qualifyEntityId(gateway, turn.sessionId)
  const chat = useWorkspaceSelector((state) => state.workspace.sessions[sessionId])
  const said = [
    outcomes[turn.outcome],
    turn.error?.replaceAll("_", " "),
    item.kind === "skill" && turn.loads === 0 ? "skill not loaded" : undefined,
  ]
  return (
    <li>
      <button
        type="button"
        className="defs-turn"
        disabled={!chat}
        onClick={() => {
          dispatch(openSession({ sessionId }))
          leave()
        }}
      >
        <span className="defs-dot-of" data-how={turn.outcome} aria-hidden="true" />
        <span className="defs-turn-words">
          <span>
            {chat ? chat.title.trim() || "Untitled chat" : "A chat that is gone"}
          </span>
          <small>{said.filter(Boolean).join(" · ")}</small>
        </span>
        <span className="defs-col defs-opt">Version {turn.version}</span>
        <span className="defs-col defs-opt">{duration(turn.durationMs)}</span>
        <span className="defs-col">{ago(turn.endedAtMs, now())}</span>
      </button>
    </li>
  )
}

export function Turns({ item }: { item: Saved }) {
  const { gateway } = useSaved()
  const [older, setOlder] = useState<readonly DefinitionTurn[]>([])
  const [isMore, setMore] = useState<boolean>()
  const [isReading, setReading] = useState(false)
  const [hasFailed, setFailed] = useState(false)
  const [shown] = useTeamRead(
    useCallback(() => gateway.turns(item), [gateway, item]),
    refKey(item),
  )
  if (shown.kind === "failed")
    return <ReadFailure text="Turns could not be read." retry={shown.retry} />
  if (shown.kind === "reading") return <div aria-busy className="defs-turnlist" />
  const { items, more } = shown.value
  if (items.length === 0) return <p className="defs-empty">No chat has used it yet.</p>
  const rows = [...items, ...older]
  const readOlder = async () => {
    setReading(true)
    setFailed(false)
    try {
      const page = await gateway.turns(item, rows[rows.length - 1].number)
      setOlder((held) => [...held, ...page.items])
      setMore(page.more)
    } catch {
      setFailed(true)
    }
    setReading(false)
  }
  return (
    <div className="defs-turnlist">
      <ul role="list">
        {rows.map((turn) => (
          <Turn key={turn.number} turn={turn} item={item} />
        ))}
      </ul>
      {hasFailed ? (
        <ReadFailure
          text="Older turns could not be read."
          retry={() => void readOlder()}
        />
      ) : (isMore ?? more) ? (
        <Button
          variant="ghost"
          size="28"
          className="defs-all"
          disabled={isReading}
          onClick={() => void readOlder()}
        >
          Show more
        </Button>
      ) : null}
    </div>
  )
}
