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
  site,
  rows,
  onReset,
}: {
  site: string
  rows: readonly PermissionRow[]
  onReset: () => void
}) {
  const [closed, setClosed] = useState("")
  const first = rows[0]
  if (!first) return null
  const said = rows
    .map(
      (row) => `${titled(row.prompt)} ${row.answer === "allow" ? "allowed" : "denied"}`,
    )
    .join(", ")
  const now = `${site} ${said}`
  if (closed === now) return null
  return (
    <NoticeBar
      icon={iconOf(first.prompt)}
      onClose={() => setClosed(now)}
      actions={<NoticeAction onClick={onReset}>Reset</NoticeAction>}
    >
      {said}
    </NoticeBar>
  )
}
