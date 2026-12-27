import { memo } from "react"
import { Breadcrumb, type BreadcrumbStep } from "@nessa-ui/react/breadcrumb"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession } from "../../adapters/store/selectors"
import type { WidgetCrumb } from "../../../widgets"

export const WidgetTrail = memo(function WidgetTrail({
  origin,
  title,
  onOrigin,
  inner = null,
}: {
  origin: string | undefined
  title: string
  onOrigin: (sessionId: string) => void
  inner?: WidgetCrumb | null
}) {
  const originTitle = useWorkspaceSelector((state) =>
    origin === undefined ? undefined : selectSession(state, origin)?.title,
  )
  const own: BreadcrumbStep[] = inner
    ? [{ label: title, onSelect: inner.back }, { label: inner.label }]
    : [{ label: title }]
  const steps: BreadcrumbStep[] =
    origin !== undefined && originTitle !== undefined
      ? [{ label: originTitle, onSelect: () => onOrigin(origin) }, ...own]
      : own
  return (
    <Breadcrumb
      className="workspace-widget-trail"
      label="Where this was opened from"
      items={steps}
    />
  )
})
