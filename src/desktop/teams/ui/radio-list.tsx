import { useRef, type CSSProperties, type KeyboardEvent, type ReactNode } from "react"
import { DesktopIcon } from "../../ui/icons"
import "./teams.css"

export interface RadioItem {
  readonly key: string
  readonly checked: boolean
  readonly disabled?: boolean
  readonly content: ReactNode
  readonly style?: CSSProperties
  readonly onPick: () => void
}

const moves: Readonly<Record<string, (at: number, last: number) => number>> = {
  ArrowDown: (at, last) => (at >= last ? 0 : at + 1),
  ArrowRight: (at, last) => (at >= last ? 0 : at + 1),
  ArrowUp: (at, last) => (at <= 0 ? last : at - 1),
  ArrowLeft: (at, last) => (at <= 0 ? last : at - 1),
  Home: () => 0,
  End: (_, last) => last,
}

export function RadioList({
  label,
  items,
  disabled = false,
  flat = false,
}: {
  label: string
  items: readonly RadioItem[]
  disabled?: boolean
  flat?: boolean
}) {
  const buttons = useRef<(HTMLButtonElement | null)[]>([])
  const enabled = items.flatMap((item, at) => (item.disabled ? [] : [at]))
  const checked = items.findIndex((item) => item.checked && !item.disabled)
  const stop = checked >= 0 ? checked : (enabled[0] ?? -1)
  const keys = (event: KeyboardEvent<HTMLDivElement>) => {
    const move = Object.hasOwn(moves, event.key) ? moves[event.key] : undefined
    if (!move || enabled.length === 0 || disabled) return
    if (event.altKey || event.metaKey || event.ctrlKey || event.shiftKey) return
    event.preventDefault()
    const from = enabled.findIndex((at) => buttons.current[at] === document.activeElement)
    const to = enabled[move(from < 0 ? 0 : from, enabled.length - 1)]
    if (to === undefined) return
    buttons.current[to]?.focus()
    items[to]?.onPick()
  }
  return (
    <div
      className="teams-card teams-choices"
      role="radiogroup"
      data-flat={flat || undefined}
      aria-label={label}
      aria-disabled={disabled || undefined}
      onKeyDown={keys}
    >
      {items.map((item, at) => (
        <button
          key={item.key}
          ref={(node) => {
            buttons.current[at] = node
          }}
          type="button"
          role="radio"
          aria-checked={item.checked}
          aria-disabled={item.disabled || undefined}
          tabIndex={at === stop ? 0 : -1}
          className="teams-choice"
          style={item.style}
          onClick={() => {
            if (!item.disabled && !disabled) item.onPick()
          }}
        >
          {item.content}
          <DesktopIcon name="check" className="teams-check" />
        </button>
      ))}
    </div>
  )
}
