import { useContext } from "react"
import { SimulatorsContext } from "../../../simulators/ui/simulators-context"
import { DesktopIcon } from "../../../ui/icons"
import { MenuItem } from "../../../ui/menu"
import { openView } from "../../adapters/store/commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"
import { simulatorView } from "../../model/companion"
import { sharedHere } from "../share-people"

export function OpenSimulatorItem({
  sessionId,
  begun,
}: {
  sessionId: string
  begun: boolean
}) {
  const dispatch = useWorkspaceDispatch()
  const isThere = useContext(SimulatorsContext) !== undefined
  if (!isThere || !begun || sharedHere(sessionId) === undefined) return null
  const companion = { appId: null, view: simulatorView }
  return (
    <MenuItem
      data-open-simulator=""
      onSelect={() => dispatch(openView({ kind: "companion", sessionId, companion }))}
    >
      <DesktopIcon name="phone" />
      Open Simulator
    </MenuItem>
  )
}
