import type { ReactNode } from "react"
import { Switch } from "@nessa-ui/react/switch"
import type { PageAccess, PageKind } from "../model/page"
import { Pick } from "./pick"
import "./publish.css"

export const accessNames: Readonly<Record<PageAccess, string>> = {
  public: "Anyone with the link",
  private: "Only people you add",
}

export const accessQuestion: Readonly<Record<PageKind, string>> = {
  app: "Who can open it",
  doc: "Who can read it",
}

export function SettingRow({
  name,
  note,
  wide = false,
  children,
}: {
  name: string
  note?: string
  wide?: boolean
  children: ReactNode
}) {
  return (
    <div className="publish-row" data-wide={wide ? "" : undefined}>
      <span className="publish-row-text">
        <span className="publish-row-name">{name}</span>
        {note === undefined ? null : <small>{note}</small>}
      </span>
      {children}
    </div>
  )
}

export function AccessRow({
  kind,
  access,
  disabled,
  onAccess,
}: {
  kind: PageKind
  access: PageAccess
  disabled: boolean
  onAccess: (access: PageAccess) => void
}) {
  return (
    <SettingRow name={accessQuestion[kind]}>
      <Pick
        value={access}
        names={accessNames}
        label={accessQuestion[kind]}
        disabled={disabled}
        onPick={onAccess}
      />
    </SettingRow>
  )
}

export function SwitchRow({
  name,
  on,
  disabled,
  onChange,
}: {
  name: string
  on: boolean
  disabled: boolean
  onChange: (on: boolean) => void
}) {
  return (
    <SettingRow name={name}>
      <Switch
        aria-label={name}
        checked={on}
        disabled={disabled}
        onCheckedChange={onChange}
      />
    </SettingRow>
  )
}
