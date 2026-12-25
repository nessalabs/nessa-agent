import type { ReactNode } from "react"
import { ChoiceMenu } from "../../ui/choice-menu"

export function Pick<T extends string>({
  value,
  names,
  label,
  disabled = false,
  onPick,
  extra,
}: {
  value: T
  names: Readonly<Record<T, string>>
  label: string
  disabled?: boolean
  onPick: (value: T) => void
  extra?: ReactNode
}) {
  return (
    <ChoiceMenu
      tone="quiet"
      align="end"
      className="publish-pick"
      value={value}
      options={(Object.keys(names) as T[]).map((id) => ({ id, label: names[id] }))}
      label={label}
      disabled={disabled}
      onChange={onPick}
      extra={extra}
    />
  )
}
