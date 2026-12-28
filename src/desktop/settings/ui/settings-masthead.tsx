import type { ReactNode } from "react"
import { PageHeader } from "@nessa-ui/react/page-header"

export function SettingsMasthead({
  title,
  headingId,
  actions,
  children,
}: {
  title: string
  headingId: string
  actions?: ReactNode
  children?: ReactNode
}) {
  return (
    <div className="settings-masthead">
      <PageHeader
        title={title}
        actions={actions}
        titleProps={{ id: headingId, className: "settings-title" }}
      />
      {children}
    </div>
  )
}
