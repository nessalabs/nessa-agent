import type { ReactNode } from "react"
import { KeyRound } from "lucide-react"
import { MiniView, MiniViewNote, MiniViewTile } from "@nessa-ui/react/mini-view"
import {
  KEY_NOT_NOW,
  KEY_READY,
  waitsForKey,
  type AgentView,
  type KeyAsk,
} from "../model/agent-view"

const answers: ReadonlyMap<string | undefined, string> = new Map([
  [KEY_READY, "Given to this chat"],
  [KEY_NOT_NOW, "Not now"],
])

export function KeyAskCard({
  view,
  ask,
  settled,
  giving,
}: {
  view: AgentView
  ask: KeyAsk
  settled?: string
  giving?: ReactNode
}) {
  const tile = (
    <MiniViewTile className="agent-view-tile">
      <KeyRound />
    </MiniViewTile>
  )
  if (settled !== undefined || !waitsForKey(view))
    return (
      <MiniViewNote
        data-view={view.viewId}
        data-view-state={view.state}
        className="agent-view-card"
        leading={tile}
        title={
          <span className="agent-view-title agent-view-key" title={ask.name}>
            {ask.name}
          </span>
        }
        detail={settled ?? answers.get(view.pressed) ?? ask.why}
      />
    )
  return (
    <MiniView
      label={`${ask.service} key`}
      data-view={view.viewId}
      data-view-state={view.state}
      className="agent-view-card agent-view"
    >
      <header className="agent-view-to">
        {tile}
        <span className="agent-view-name nessa-text-4">
          <span>{`${ask.service} key`}</span>
          <span className="agent-view-subject">{ask.why}</span>
        </span>
      </header>
      {giving ?? <p className="agent-view-key agent-view-key-alone">{ask.name}</p>}
    </MiniView>
  )
}
