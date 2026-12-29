import { useContext } from "react"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import {
  selectGatewaysById,
  selectReadableGateways,
} from "../../workspace/adapters/store/selectors"
import { pickerMachines, type PickerMachine } from "../model/picker-machines"
import { MachineFoldersContext } from "./machine-folders-context"

export function usePickerMachines(on?: string): readonly PickerMachine[] {
  const gateways = useWorkspaceSelector(selectGatewaysById)
  const readable = useWorkspaceSelector(selectReadableGateways)
  return pickerMachines(
    readable.map(
      (gatewayId) =>
        gateways[gatewayId] ?? { gatewayId, label: "This Mac", isLocal: true },
    ),
    on,
  )
}

export function useCanChooseFolder(on: string): boolean {
  const machines = usePickerMachines(on)
  return useContext(MachineFoldersContext) !== undefined && machines.length > 0
}
