import { DesktopIcon } from "../../../ui/icons"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectRunsInTheCloud } from "../../adapters/store/selectors"

export function CloudSign({
  sessionId,
  className,
}: {
  sessionId: string
  className?: string
}) {
  const isThere = useWorkspaceSelector((state) => selectRunsInTheCloud(state, sessionId))
  return isThere ? (
    <DesktopIcon
      name="cloudDevice"
      size={13}
      className={className}
      role="img"
      aria-label="In the cloud"
      data-cloud-sign=""
    />
  ) : null
}
