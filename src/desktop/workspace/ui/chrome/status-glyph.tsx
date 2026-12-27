import type { SessionStatus } from "../../model/workspace-index"
import { statusLabels } from "../../model/session-groups"
import { tooltip } from "../../../ui/tooltip"
import { useSettledWorking } from "./use-settled-working"

type GlyphKind = SessionStatus | "unread"

const glyphLabels: Readonly<Record<GlyphKind, string>> = {
  ...statusLabels,
  unread: "Unread",
}

export function StatusGlyph({
  status: reported,
  idle = false,
  flush = false,
  decorative = false,
}: {
  status: GlyphKind
  idle?: boolean
  flush?: boolean
  decorative?: boolean
}) {
  const settled = useSettledWorking(reported === "running")
  const status =
    reported === "running" && !settled
      ? "idle"
      : reported === "idle" && settled
        ? "running"
        : reported
  if (status === "idle")
    return idle ? (
      <span className="workspace-status" data-status="idle" aria-hidden="true" />
    ) : null
  const says = decorative
    ? { "aria-hidden": true as const }
    : {
        role: "img",
        "aria-label": glyphLabels[status],
        ...tooltip(glyphLabels[status]),
      }
  return (
    <span
      className="workspace-status"
      data-status={status}
      data-flush={flush || undefined}
      {...says}
    />
  )
}
