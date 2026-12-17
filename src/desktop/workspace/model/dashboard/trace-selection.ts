import { sameTarget, type TraceTarget } from "./trace"

export interface TraceSelection {
  readonly version: string
  readonly shown: readonly TraceTarget[]
  readonly full: boolean
}

export type TraceEvent =
  | { readonly kind: "open"; readonly target: TraceTarget }
  | { readonly kind: "follow"; readonly target: TraceTarget }
  | { readonly kind: "drill"; readonly target: TraceTarget }
  | { readonly kind: "back" }
  | { readonly kind: "close" }
  | { readonly kind: "maximize" }
  | { readonly kind: "restore" }
  | {
      readonly kind: "replaced"
      readonly version: string
      readonly exists: (target: TraceTarget) => boolean
    }

export function traceSelection(version: string): TraceSelection {
  return { version, shown: [], full: false }
}

export function shownTarget(selection: TraceSelection): TraceTarget | undefined {
  return selection.shown.at(-1)
}

export function nextSelection(
  selection: TraceSelection,
  event: TraceEvent,
): TraceSelection {
  const next = moved(selection, event)
  return next.full && next.shown.length === 0 ? { ...next, full: false } : next
}

function moved(selection: TraceSelection, event: TraceEvent): TraceSelection {
  const top = shownTarget(selection)
  switch (event.kind) {
    case "open":
      return top && selection.shown.length === 1 && sameTarget(top, event.target)
        ? { ...selection, shown: [] }
        : { ...selection, shown: [event.target] }
    case "follow":
      if (!top) return { ...selection, shown: [event.target] }
      return sameTarget(top, event.target)
        ? selection
        : { ...selection, shown: [...selection.shown, event.target] }
    case "drill":
      return { ...selection, shown: [event.target], full: true }
    case "back":
      return { ...selection, shown: selection.shown.slice(0, -1) }
    case "close":
      return { ...selection, shown: [], full: false }
    case "maximize":
      return { ...selection, full: true }
    case "restore":
      return { ...selection, full: false }
    case "replaced": {
      const kept: TraceTarget[] = []
      for (const target of selection.shown) {
        const last = kept.at(-1)
        if (event.exists(target) && !(last && sameTarget(last, target))) kept.push(target)
      }
      return { ...selection, version: event.version, shown: kept }
    }
  }
}
