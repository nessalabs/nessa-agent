import type { CSSProperties, KeyboardEvent, ReactNode } from "react"

const steps: Readonly<Record<string, number>> = {
  ArrowRight: 1,
  ArrowDown: 1,
  ArrowLeft: -1,
  ArrowUp: -1,
}

export function ChoiceRow<T extends string>({
  className,
  item,
  label,
  values,
  value,
  onChange,
  draw,
  styleOf,
}: {
  className: string
  item: string
  label: string
  values: readonly T[]
  value: T
  onChange: (value: T) => void
  draw?: (value: T) => ReactNode
  styleOf?: (value: T) => CSSProperties
}) {
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (!Object.hasOwn(steps, event.key)) return
    event.preventDefault()
    const next =
      (values.indexOf(value) + steps[event.key] + values.length) % values.length
    onChange(values[next])
    event.currentTarget.querySelectorAll<HTMLElement>('[role="radio"]')[next]?.focus()
  }
  return (
    <div className={className} role="radiogroup" aria-label={label} onKeyDown={onKeyDown}>
      {values.map((each) => (
        <button
          key={each}
          type="button"
          role="radio"
          aria-label={each}
          aria-checked={each === value}
          tabIndex={each === value ? 0 : -1}
          className={item}
          style={styleOf?.(each)}
          onClick={() => onChange(each)}
        >
          {draw?.(each)}
        </button>
      ))}
    </div>
  )
}
