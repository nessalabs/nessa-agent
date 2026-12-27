import { EmptyState } from "@nessa-ui/react/empty-state"
import { DesktopIcon } from "../../../ui/icons"

export function AllClear() {
  return (
    <EmptyState
      className="agents-clear"
      role="status"
      title={
        <>
          <span className="agents-clear-mark" aria-hidden="true">
            <DesktopIcon name="check" />
          </span>
          Nothing needs you
        </>
      }
      description="Agents’ questions and requests wait here."
    />
  )
}
