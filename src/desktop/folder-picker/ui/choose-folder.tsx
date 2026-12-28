import { useContext, useRef, useState } from "react"
import { useClock } from "../../../clock"
import { useOwnProjects } from "../../issues/ui/own-projects"
import { LOCAL_GATEWAY_ID } from "../../workspace/model/gateway-id"
import FolderWindow from "./folder-window"
import { MachineFoldersContext } from "./machine-folders-context"
import { usePickerMachines } from "./use-picker-machines"

export interface ChosenFolder {
  readonly machineId: string
  readonly machineName: string
  readonly path: string
}

export interface FolderChoice {
  readonly asks?: string
  readonly on?: string
  readonly start?: { readonly machineId: string; readonly path?: string }
  readonly leavesFocus?: boolean
  readonly onDone: (chosen: ChosenFolder | null) => void
}

export default function ChooseFolder({
  asks,
  on,
  start,
  leavesFocus = false,
  onDone,
}: FolderChoice) {
  const source = useContext(MachineFoldersContext)
  const machines = usePickerMachines(on)
  const projects = useOwnProjects()
  const clock = useClock()
  const [now] = useState(clock)
  const chose = useRef(false)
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
          : { machineId: machines[0]?.machineId ?? on ?? LOCAL_GATEWAY_ID }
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
