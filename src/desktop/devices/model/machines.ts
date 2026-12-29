import { cloudProvider, type Cloud } from "../../clouds/model/clouds"
import { gatewayStatusLabel, type GatewaySnapshot } from "../../workspace"
import {
  hubCard,
  machineLoad,
  type DeviceMachine,
  type DeviceStatus,
  type MachineLoad,
} from "./devices"

export interface Machine {
  readonly gatewayId: string
  readonly name: string
  readonly art: "laptop" | "server" | { readonly cloud: Cloud }
  readonly kind?: string
  readonly status: DeviceStatus
  readonly said?: string
  readonly load?: MachineLoad
}

export interface MachineRead {
  readonly machine?: DeviceMachine | undefined
  readonly answered: boolean
}

export type MachineReads = ReadonlyMap<string, MachineRead>

export function readAgain(
  last: MachineRead | undefined,
  answer: { readonly ok: boolean; readonly value?: DeviceMachine | undefined },
): MachineRead {
  return answer.ok
    ? { answered: true, machine: answer.value }
    : { answered: false, machine: last?.machine }
}

export function isMachine(gateway: GatewaySnapshot): boolean {
  return gateway.isOrganization !== true
}

function dot(status: GatewaySnapshot["status"]): DeviceStatus {
  return status === "connected"
    ? "online"
    : status === "connecting" || status === "reconnecting" || status === "waking"
      ? "waiting"
      : "offline"
}

export function machinesOf(
  gateways: readonly GatewaySnapshot[],
  reads: MachineReads,
): readonly Machine[] {
  return gateways
    .filter(isMachine)
    .map((gateway) => {
      const connected = gateway.status === "connected"
      const last = reads.get(gateway.gatewayId)
      const read = last?.machine
      const silent = connected && last?.answered === false
      const cloud = gateway.cloudBox?.cloud
      return {
        gatewayId: gateway.gatewayId,
        name: gateway.isLocal && read ? hubCard(read).name : gateway.label,
        art: gateway.isLocal
          ? ("laptop" as const)
          : cloud
            ? { cloud }
            : ("server" as const),
        kind: gateway.isLocal
          ? read && "This Mac"
          : gateway.sshHost
            ? "Over SSH"
            : cloud
              ? cloudProvider(cloud).name
              : "Remote",
        status: silent ? ("offline" as const) : dot(gateway.status),
        ...(silent
          ? { said: "Not answering" }
          : connected
            ? {}
            : { said: gatewayStatusLabel(gateway.status) }),
        ...(connected && !silent && read ? { load: machineLoad(read) } : {}),
        local: gateway.isLocal,
      }
    })
    .sort((a, b) => Number(b.local) - Number(a.local))
    .map(({ local: _local, ...machine }) => machine)
}
