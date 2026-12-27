import type { WidgetRef } from "../model/widget-ref"
import type { WidgetState } from "../model/widget-state"

export const samplePluginId = "sample"

const ref = (id: string): WidgetRef => ({ plugin: samplePluginId, id })

export const sampleWidgets = {
  trail: ref("trail"),
  notes: ref("notes"),
  unread: ref("unread"),
  missing: ref("missing"),
  off: ref("off"),
  unshowable: ref("unshowable"),
  unregistered: { plugin: "not-registered", id: "anything" },
} as const satisfies Record<string, WidgetRef>

export function sampleState(id: string, origin: string): WidgetState {
  switch (id) {
    case sampleWidgets.trail.id:
      return { kind: "ready", title: "Sample trail", origin }
    case sampleWidgets.notes.id:
      return { kind: "ready", title: "Sample notes", origin }
    case sampleWidgets.unread.id:
      return { kind: "unread" }
    case sampleWidgets.off.id:
      return { kind: "off" }
    case sampleWidgets.unshowable.id:
      return { kind: "unshowable" }
    default:
      return { kind: "missing" }
  }
}
