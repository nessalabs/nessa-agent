export interface DeviceMachine {
  readonly hostname: string
  readonly os: string
  readonly osVersion: string
  readonly arch: string
  readonly cpus: number
  readonly cpuPermille: number
  readonly memoryTotalBytes: number
  readonly memoryUsedBytes: number
  readonly diskTotalBytes: number
  readonly diskUsedBytes: number
}

export type DeviceStatus = "online" | "offline" | "ready" | "waiting"

export interface HubCard {
  readonly name: string
  readonly system: string
  readonly cpu: Usage
  readonly memory: Usage
  readonly disk: Usage
}

export interface Usage {
  readonly fraction: number
  readonly value: string
  readonly of: string
}

const GB = 1024 ** 3

function usage(used: number, total: number): Usage {
  const fraction = total > 0 ? Math.min(1, used / total) : 0
  return { fraction, value: bytes(used), of: total > 0 ? `of ${bytes(total)}` : "" }
}

export function bytes(value: number): string {
  if (value >= 1024 * GB) return `${trim(value / (1024 * GB))} TB`
  if (value >= GB) return `${Math.round(value / GB)} GB`
  return `${Math.round(value / 1024 ** 2)} MB`
}

function trim(value: number): string {
  return value >= 10 ? String(Math.round(value)) : value.toFixed(1).replace(/\.0$/, "")
}

function cpu(machine: DeviceMachine): Usage {
  const fraction = Math.min(1, machine.cpuPermille / 1000)
  return { fraction, value: `${Math.round(fraction * 100)}%`, of: "" }
}

export function systemName(machine: DeviceMachine): string {
  const family =
    machine.os === "macos"
      ? "macOS"
      : machine.os === "windows"
        ? "Windows"
        : machine.os === "linux"
          ? "Linux"
          : machine.os || "Unknown system"
  const version = machine.osVersion ? ` ${machine.osVersion}` : ""
  const chip = machine.arch === "aarch64" ? " · Apple silicon" : ""
  return `${family}${version}${machine.os === "macos" ? chip : ""}`
}

export function hubCard(machine: DeviceMachine): HubCard {
  return {
    name: machine.hostname || "This Mac",
    system: systemName(machine),
    cpu: cpu(machine),
    memory: usage(machine.memoryUsedBytes, machine.memoryTotalBytes),
    disk: usage(machine.diskUsedBytes, machine.diskTotalBytes),
  }
}

export function statusWord(status: DeviceStatus): string {
  switch (status) {
    case "online":
      return "Online"
    case "offline":
      return "Offline"
    case "ready":
      return "Ready"
    case "waiting":
      return "Waiting"
  }
}

export function cloudListed<State extends string>(
  state: State | null | undefined,
): state is Extract<State, "connected"> {
  return state === "connected"
}
