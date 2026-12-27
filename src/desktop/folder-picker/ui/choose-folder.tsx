import { useContext, useRef, useState } from "react"
import { useClock } from "../../../clock"
import { useOwnProjects } from "../../issues/ui/own-projects"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import {
  selectGatewaysById,
  selectReadableGateways,
} from "../../workspace/adapters/store/selectors"
import { LOCAL_GATEWAY_ID } from "../../workspace/model/gateway-id"
import { pickerMachines } from "../model/picker-machines"
import FolderWindow from "./folder-window"
import { MachineFoldersContext } from "./machine-folders-context"

export interface ChosenFolder {
  readonly machineId: string
  readonly machineName: string
  readonly path: string
}

export default function ChooseFolder({
  asks,
  here = false,
  start,
  leavesFocus = false,
  onDone,
}: {
  asks?: string
  here?: boolean
  start?: { readonly machineId: string; readonly path?: string }
  leavesFocus?: boolean
  onDone: (chosen: ChosenFolder | null) => void
}) {
  const source = useContext(MachineFoldersContext)
  const gateways = useWorkspaceSelector(selectGatewaysById)
  const readable = useWorkspaceSelector(selectReadableGateways)
  const projects = useOwnProjects()
  const clock = useClock()
  const [now] = useState(clock)
  const chose = useRef(false)
  const machines = pickerMachines(
    readable.map(
      (gatewayId) =>
        gateways[gatewayId] ?? { gatewayId, label: "This Mac", isLocal: true },
    ),
    here,
  )
  if (!source) return null
  return (
    <FolderWindow
      source={source}
      machines={machines}
      projects={(machineId) =>
        projects.flatMap(({ name, folder, gatewayId = LOCAL_GATEWAY_ID }) =>
          folder && gatewayId === machineId ? [{ name, path: folder }] : [],
        )
      }
      asks={asks}
      start={
        start && machines.some(({ machineId }) => machineId === start.machineId)
          ? start
          : { machineId: machines[0]?.machineId ?? LOCAL_GATEWAY_ID }
      }
      now={now}
      onCancel={() => onDone(null)}
      onFocusReturn={(event) => {
        if (leavesFocus && chose.current) event.preventDefault()
      }}
      onChoose={({ machine: { machineId, name }, path }) => {
        chose.current = true
        onDone({ machineId, machineName: name, path })
      }}
    />
  )
}
