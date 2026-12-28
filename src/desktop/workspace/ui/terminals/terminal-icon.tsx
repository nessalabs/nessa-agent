import { memo } from "react"
import { AppFace, listFaceSize } from "../../../ui/app-face/app-face"
import { tooltip } from "../../../ui/tooltip"
import {
  terminalAgentName,
  terminalStatusLine,
  type TerminalAgent,
  type TerminalProgramStatus,
} from "../../model/terminal"
import { StatusGlyph } from "../chrome/status-glyph"
import "./terminal-icon.css"

export const TerminalIcon = memo(function TerminalIcon({
  agent,
  size = 18,
}: {
  agent: TerminalAgent | null
  size?: number
}) {
  return (
    <AppFace
      face={agent ? { kind: "agent", agent } : { kind: "terminal" }}
      size={listFaceSize(size)}
    />
  )
})

export const TerminalStatusIndicator = memo(function TerminalStatusIndicator({
  status,
  decorative = false,
}: {
  status: TerminalProgramStatus | undefined
  decorative?: boolean
}) {
  if (!status) return null
  switch (status.state) {
    case "idle":
      return null
    case "blocked":
      return <StatusGlyph status="needs-you" decorative={decorative} />
    case "working":
      return <StatusGlyph status="running" decorative={decorative} />
    case "done":
      return <StatusGlyph status="unread" decorative={decorative} />
    case "error": {
      const label = terminalStatusLine(status)
      const says = decorative
        ? { "aria-hidden": true as const }
        : {
            role: "img",
            "aria-label": label,
            ...tooltip(label),
          }
      return (
        <span
          className="workspace-status workspace-terminal-error-dot"
          data-status="error"
          {...says}
        />
      )
    }
  }
})

export function terminalStatusSummary(
  agent: TerminalAgent | null,
  status: TerminalProgramStatus | undefined,
): string | undefined {
  const parts: string[] = []
  if (agent) parts.push(terminalAgentName(agent))
  if (status && status.state !== "idle") parts.push(terminalStatusLine(status))
  return parts.length > 0 ? parts.join(" · ") : undefined
}
