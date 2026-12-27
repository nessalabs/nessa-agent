import { useCallback, useSyncExternalStore } from "react"
import type { WidgetState } from "../../model/widget-state"
import type { AppWidgetPlugin } from "../../ui/plugin"
import type { CallRead } from "../application/ports"

export function useAppCall(plugin: AppWidgetPlugin, id: string): CallRead {
  const { calls } = plugin.ports
  const subscribe = useCallback(
    (listener: () => void) => calls.subscribe(id, listener),
    [calls, id],
  )
  const read = useCallback(() => calls.read(id), [calls, id])
  return useSyncExternalStore(subscribe, read, read)
}

export function appWidgetState(call: CallRead): WidgetState {
  switch (call.kind) {
    case "unread":
      return { kind: "unread" }
    case "missing":
      return { kind: "missing" }
    case "known":
      return { kind: "ready", title: call.call.tool, origin: call.call.sessionId }
  }
}
