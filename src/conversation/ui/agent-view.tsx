import type { ReactNode } from "react"
import {
  MiniView,
  MiniViewAction,
  MiniViewNote,
  MiniViewTile,
} from "@nessa-ui/react/mini-view"
import { pressedLabel, type AgentView, type AgentViewAction } from "../model/agent-view"
import type { TimerPress } from "../model/view-timer"
import { TimerCard } from "./timer-card"
import { KeyAskCard } from "./key-ask"
import "./agent-view.css"

const initial = (name: string): string =>
  [...name.replace(/^[^\p{L}\p{N}]+/u, "")][0]?.toLocaleUpperCase() ?? "·"

export const stackWhenCrowded = (row: HTMLElement | null) => {
  if (!row || typeof ResizeObserver === "undefined") return
  let width = -1
  const place = () => {
    if (row.clientWidth === width) return
    width = row.clientWidth
    row.removeAttribute("data-stacked")
    const buttons = [...row.children] as HTMLElement[]
    const gaps = parseFloat(getComputedStyle(row).columnGap) * (buttons.length - 1)
    const needed = buttons.reduce((sum, button) => sum + button.offsetWidth, gaps)
    row.toggleAttribute("data-stacked", needed > width)
  }
  const observer = new ResizeObserver(place)
  observer.observe(row)
  return () => observer.disconnect()
}

export function AgentViewCard({
  view,
  pressing,
  disabled = false,
  settled,
  giving,
  onPress,
  onTimer,
}: {
  view: AgentView
  pressing?: string
  disabled?: boolean
  settled?: string
  giving?: ReactNode
  onPress: (action: AgentViewAction) => void
  onTimer: (press: TimerPress) => Promise<void>
}) {
  if (view.kind === "timer" && view.timer)
    return (
      <TimerCard view={view} facts={view.timer} disabled={disabled} onTimer={onTimer} />
    )
  if (view.key)
    return <KeyAskCard view={view} ask={view.key} settled={settled} giving={giving} />
  const draft = view.kind === "message" ? view.message : undefined
  if (!draft) return <p className="agent-view-fallback">{view.fallback}</p>
  const tile = (
    <MiniViewTile tone="blue" className="agent-view-tile">
      {initial(draft.to)}
    </MiniViewTile>
  )
  const chosen = pressedLabel(view)
  if (view.state !== "open")
    return (
      <MiniViewNote
        data-view={view.viewId}
        data-view-state={view.state}
        className="agent-view-card"
        leading={tile}
        title={
          <span
            className="agent-view-title"
            title={draft.to}
          >{`Message to ${draft.to}`}</span>
        }
        detail={chosen === undefined ? draft.text : `You chose ${chosen}`}
      />
    )
  return (
    <MiniView
      label={`Message to ${draft.to}`}
      data-view={view.viewId}
      data-view-state={view.state}
      className="agent-view-card agent-view"
    >
      <header className="agent-view-to">
        {tile}
        <span className="agent-view-name nessa-text-5">
          <span>{draft.to}</span>
          {draft.subject === undefined ? null : (
            <span className="agent-view-subject">{draft.subject}</span>
          )}
        </span>
      </header>
      <p className="agent-view-words">{draft.text}</p>
      {view.actions?.length ? (
        <footer
          key={view.actions.map(({ label }) => label).join("\n")}
          ref={stackWhenCrowded}
          className="agent-view-actions"
        >
          {view.actions
            .map((action, index) => (
              <MiniViewAction
                key={action.id}
                emphasis={index === 0 ? "main" : "quiet"}
                disabled={disabled || pressing !== undefined}
                aria-busy={pressing === action.id || undefined}
                onClick={() => onPress(action)}
              >
                {action.label}
              </MiniViewAction>
            ))
            .reverse()}
        </footer>
      ) : null}
    </MiniView>
  )
}
