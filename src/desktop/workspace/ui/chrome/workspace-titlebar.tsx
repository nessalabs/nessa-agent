import type { ReactNode } from "react"

export function WorkspaceTitlebar({ children }: { children: ReactNode }) {
  return (
    <div className="workspace-titlebar">
      <div className="workspace-titlebar-controls">{children}</div>
    </div>
  )
}
