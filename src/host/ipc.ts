import type { Options as EventOptions } from "@tauri-apps/api/event"
import type {
  HostCommandArgs,
  HostCommandName,
  HostCommandResult,
  HostCommands,
  HostEventName,
  HostEvents,
} from "./ipc-contract"

type BinaryHostCommandName = {
  [K in HostCommandName]: HostCommands[K]["args"] extends Uint8Array ? K : never
}[HostCommandName]

export async function invokeHost<K extends HostCommandName>(
  ...args: HostCommandArgs<K> extends undefined
    ? [command: K]
    : [command: K, payload: HostCommandArgs<K>]
): Promise<HostCommandResult<K>> {
  const { invoke } = await import("@tauri-apps/api/core")
  const [command, payload] = args
  if (payload === undefined) {
    return invoke<HostCommandResult<K>>(command)
  }
  return invoke<HostCommandResult<K>>(command, payload as Record<string, unknown>)
}

export async function invokeHostBinary<K extends BinaryHostCommandName>(
  command: K,
  payload: HostCommands[K]["args"],
  headers: Record<string, string>,
): Promise<HostCommandResult<K>> {
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<HostCommandResult<K>>(command, payload, { headers })
}

export async function listenHost<K extends HostEventName>(
  event: K,
  handler: (payload: HostEvents[K]) => void,
  options?: EventOptions,
): Promise<() => void> {
  const { listen } = await import("@tauri-apps/api/event")
  if (options === undefined) {
    return listen<HostEvents[K]>(event, ({ payload }) => handler(payload))
  }
  return listen<HostEvents[K]>(event, ({ payload }) => handler(payload), options)
}
