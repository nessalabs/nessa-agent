import type { ReactNode } from "react"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import { Switch } from "@nessa-ui/react/switch"
import { CRITICAL_WORDS, type AskLine } from "../model/ask-words"
import { type AskName } from "../model/setup-sheet"
import "./ask-cards.css"

export function AskRow({
  line,
  on,
  pending,
  waits,
  onTurn,
  children,
  ...data
}: {
  line: AskLine
  on: boolean
  pending?: boolean
  waits?: boolean
  onTurn: (on: boolean) => void
  children?: ReactNode
}) {
  return (
    <SettingsRow
      label={line.facts.label}
      detail={line.facts.detail}
      pending={pending}
      {...data}
      control={
        <Switch
          className="ask-switch"
          checked={on}
          aria-disabled={waits || undefined}
          onCheckedChange={onTurn}
        />
      }
    >
      {children}
    </SettingsRow>
  )
}

export function CriticalAsks<Name extends AskName>({
  lines,
  disabled,
  children,
}: {
  lines: readonly AskLine<Name>[]
  disabled?: boolean
  children: (line: AskLine<Name>) => ReactNode
}) {
  if (lines.length === 0) return null
  return (
    <div className="ask-cards-critical">
      {lines.map((line, index) => (
        <SettingsGroup
          key={line.name}
          title={index === 0 ? CRITICAL_WORDS : undefined}
          tone="critical"
          disabled={disabled}
        >
          {children(line)}
        </SettingsGroup>
      ))}
    </div>
  )
}
