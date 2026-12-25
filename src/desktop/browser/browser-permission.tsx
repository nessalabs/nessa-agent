import { useState } from "react"
import type { DesktopIconRole } from "../ui/icons"
import type { PermissionRow } from "./browser-everyday"
import { NoticeAction, NoticeBar } from "./browser-notices"

function titled(prompt: string): string {
  return prompt.charAt(0).toUpperCase() + prompt.slice(1)
}

function iconOf(prompt: string): DesktopIconRole {
  return prompt === "microphone" ? "microphone" : "access"
}

export function PermissionPrompt({
  origin,
  prompt,
  onAllow,
  onDeny,
}: {
  origin: string
  prompt: string
  onAllow: () => void
  onDeny: () => void
}) {
  return (
    <NoticeBar
      asks
      icon={iconOf(prompt)}
      actions={
        <>
          <NoticeAction onClick={onDeny}>Deny</NoticeAction>
          <NoticeAction onClick={onAllow}>Allow</NoticeAction>
        </>
      }
    >
      {origin} wants the {prompt}
    </NoticeBar>
  )
}

export function PermissionMemory({
  rows,
  onReset,
}: {
  rows: readonly PermissionRow[]
  onReset: () => void
}) {
  const [closed, setClosed] = useState<string | null>(null)
  const first = rows[0]
  const said = rows
    .map(
      (row) => `${titled(row.prompt)} ${row.answer === "allow" ? "allowed" : "denied"}`,
    )
    .join(", ")
  if (closed !== null && closed !== said) setClosed(null)
  if (!first || closed === said) return null
  return (
    <NoticeBar
      icon={iconOf(first.prompt)}
      onClose={() => setClosed(said)}
      actions={<NoticeAction onClick={onReset}>Reset</NoticeAction>}
    >
      {said}
    </NoticeBar>
  )
}
