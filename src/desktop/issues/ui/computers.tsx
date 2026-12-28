import { useMemo } from "react"
import { storedPreference } from "../../adapters/stored-preference"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectGateways } from "../../workspace/adapters/store/selectors"
import {
  computersOf,
  parseComputerFilter,
  serializeComputerFilter,
  shownFilter,
  type Computer,
  type ComputerFilter,
} from "../model/computers"
import type { DesktopIconRole } from "../../ui/icons"

export const computerFilterPreference = storedPreference({
  key: "nessa.desktop.computer-filter",
  event: "nessa:computer-filter",
  parse: parseComputerFilter,
  serialize: serializeComputerFilter,
})

export function useComputers(): {
  readonly computers: readonly Computer[]
  readonly filter: ComputerFilter
  readonly choose: (filter: ComputerFilter) => void
} {
  const gateways = useWorkspaceSelector(selectGateways)
  const computers = useMemo(() => computersOf(gateways), [gateways])
  const [chosen, choose] = computerFilterPreference.usePreference()
  const filter = useMemo(() => shownFilter(chosen, computers), [chosen, computers])
  return { computers, filter, choose }
}

export function computerIcon(computer: Computer): DesktopIconRole {
  switch (computer.kind) {
    case "local":
      return "device"
    case "cloud":
      return "cloudDevice"
    case "ssh":
    case "remote":
      return "server"
  }
}
