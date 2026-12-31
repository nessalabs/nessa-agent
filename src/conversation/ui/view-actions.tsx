import { MiniViewAction } from "@nessa-ui/react/mini-view"
import type { AgentViewAction } from "../model/agent-view"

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

export function ViewActions({
  actions,
  pressing,
  only,
  disabled,
  onChoose,
}: {
  actions: readonly AgentViewAction[] | undefined
  pressing: string | undefined
  only?: string
  disabled: boolean
  onChoose: (action: AgentViewAction) => void
}) {
  if (!actions?.length) return null
  return (
    <footer
      key={actions.map(({ label }) => label).join("\n")}
      ref={stackWhenCrowded}
      className="agent-view-actions"
    >
      {actions
        .map((action, index) => (
          <MiniViewAction
            key={action.id}
            emphasis={index === 0 ? "main" : "quiet"}
            disabled={
              disabled ||
              pressing !== undefined ||
              (only !== undefined && only !== action.id)
            }
            aria-busy={pressing === action.id || undefined}
            onClick={() => onChoose(action)}
          >
            {action.label}
          </MiniViewAction>
        ))
        .reverse()}
    </footer>
  )
}
