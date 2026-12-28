import type { ReactNode } from "react"
import { Badge } from "@nessa-ui/react/badge"
import { SidebarMenuItem } from "@nessa-ui/react/sidebar"
import { DesktopIcon } from "../../../ui/icons"
import { tooltip } from "../../../ui/tooltip"
import { statusLabels } from "../../model/session-groups"
import { WorkingWords } from "../chrome/working-words"

export function SidebarRow({
  icon,
  label,
  title,
  shortcut,
  className,
  active,
  current,
  unread,
  badge,
  badgeTone,
  badgeLabel,
  running,
  submenu,
  actions,
  onClick,
}: {
  icon: Parameters<typeof DesktopIcon>[0]["name"]
  label: string
  title?: string
  shortcut?: string
  className?: string
  active: boolean
  current: boolean
  unread?: boolean
  badge?: number
  badgeTone?: "needs"
  badgeLabel?: string
  running?: boolean
  submenu?: ReactNode
  actions?: ReactNode
  onClick: () => void
}) {
  return (
    <SidebarMenuItem
      size="xs"
      className={className}
      isActive={active}
      unread={unread}
      aria-current={current ? "page" : undefined}
      aria-label={[
        label,
        badge ? (badgeLabel ?? String(badge)) : running ? statusLabels.running : null,
      ]
        .filter(Boolean)
        .join(" ")}
      {...trailingRoom(badge ? { count: badge } : null)}
      data-row-actions={actions ? "" : undefined}
      {...tooltip(title ?? "", { shortcut })}
      onClick={onClick}
      icon={<SidebarRowIcon name={icon} />}
      badge={
        badge ? (
          <Badge
            variant="secondary"
            className="workspace-badge"
            data-tone={badgeTone}
            aria-hidden
          >
            {badge}
          </Badge>
        ) : undefined
      }
      trailing={
        actions ? <span className="workspace-row-actions">{actions}</span> : undefined
      }
      showTrailingOnHover={Boolean(actions)}
      submenu={submenu}
    >
      <WorkingWords working={Boolean(running)}>{label}</WorkingWords>
    </SidebarMenuItem>
  )
}

export function SidebarRowIcon({
  name,
}: {
  name: Parameters<typeof DesktopIcon>[0]["name"]
}) {
  return (
    <span className="workspace-row-icon">
      <DesktopIcon name={name} />
    </span>
  )
}

function trailingRoom(
  trailing: { count: number } | null,
): Record<string, string | undefined> {
  if (trailing === null) return {}
  return {
    "data-trailing": "count",
    "data-digits": String(Math.min(String(trailing.count).length, 3)),
  }
}
