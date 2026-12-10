import type {
  GatewayConnectionState,
  GatewaySnapshot,
} from "../../workspace/model/gateway-id"
import { channelOnGateway, homeGateway } from "../../workspace/model/project-join"
import type { Channel } from "../../workspace/model/workspace-index"

export type ComputerKind = "local" | "ssh" | "cloud" | "remote"

export interface Computer {
  readonly gatewayId: string
  readonly label: string
  readonly kind: ComputerKind
  readonly status: GatewayConnectionState
}

export type ComputerFilter = "all" | { readonly gatewayId: string }

export const ALL_COMPUTERS = "all"

export function computersOf(gateways: readonly GatewaySnapshot[]): readonly Computer[] {
  const kindOf = (gateway: GatewaySnapshot): ComputerKind =>
    gateway.isLocal
      ? "local"
      : gateway.sshHost
        ? "ssh"
        : gateway.cloudBox
          ? "cloud"
          : "remote"
  return gateways
    .map((gateway) => ({
      gatewayId: gateway.gatewayId,
      label: gateway.label,
      kind: kindOf(gateway),
      status: gateway.status,
    }))
    .sort(
      (a, b) =>
        Number(b.kind === "local") - Number(a.kind === "local") ||
        a.label.localeCompare(b.label) ||
        a.gatewayId.localeCompare(b.gatewayId),
    )
}

export function parseComputerFilter(stored: unknown): ComputerFilter {
  return typeof stored !== "string" || stored === "" || stored === ALL_COMPUTERS
    ? "all"
    : { gatewayId: stored }
}

export function serializeComputerFilter(filter: ComputerFilter): string {
  return filter === "all" ? ALL_COMPUTERS : filter.gatewayId
}

export function shownFilter(
  chosen: ComputerFilter,
  computers: readonly Computer[],
): ComputerFilter {
  if (chosen === "all" || computers.length < 2) return "all"
  return computers.some((computer) => computer.gatewayId === chosen.gatewayId)
    ? chosen
    : "all"
}

export function shows(filter: ComputerFilter, gatewayId: string): boolean {
  return filter === "all" || filter.gatewayId === gatewayId
}

export type Placed = Pick<Channel, "id" | "places">

export function showsProject(filter: ComputerFilter, channel: Placed): boolean {
  return filter === "all" || channelOnGateway(channel, filter.gatewayId) !== undefined
}

export interface ProjectGroup<C> {
  readonly computer: Computer | null
  readonly headed: boolean
  readonly channels: readonly C[]
}

export function projectGroups<C extends Placed>(
  channels: readonly C[],
  computers: readonly Computer[],
  filter: ComputerFilter,
): readonly ProjectGroup<C>[] {
  const shown = channels.filter((channel) => showsProject(filter, channel))
  if (computers.length < 2 || filter !== "all")
    return [
      {
        computer:
          filter === "all"
            ? null
            : (computers.find((each) => each.gatewayId === filter.gatewayId) ?? null),
        headed: false,
        channels: shown,
      },
    ]
  const known = new Set(computers.map((computer) => computer.gatewayId))
  const groups: ProjectGroup<C>[] = computers.map((computer) => ({
    computer,
    headed: true,
    channels: shown.filter((channel) => homeGateway(channel) === computer.gatewayId),
  }))
  const rest = shown.filter((channel) => !known.has(homeGateway(channel)))
  if (rest.length > 0) groups.push({ computer: null, headed: false, channels: rest })
  return groups
}
