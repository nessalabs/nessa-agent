import type { OfferedPlaces, WidgetAnswer, WidgetPlace } from "./widget-state"

export type HostDraws =
  | { readonly kind: "view" }
  | { readonly kind: "row"; readonly title: string }
  | { readonly kind: "waiting"; readonly name: string }
  | { readonly kind: "line"; readonly text: string; readonly closes: boolean }

export const hostLines = {
  missing: "This is no longer available",
  off: "Turned off in Settings › Advanced › Experimental",
  unshowable: "Can't show this here",
} as const

export function closesIn(place: WidgetPlace): boolean {
  return place !== "inline"
}

export function hostDraws(
  place: WidgetPlace,
  answer: WidgetAnswer,
  offered: OfferedPlaces,
  openElsewhere = false,
): HostDraws {
  const closes = closesIn(place)
  if (!answer.registered) return { kind: "line", text: hostLines.unshowable, closes }
  const { state } = answer
  switch (state.kind) {
    case "ready":
      if (place === "inline")
        return offered.inline && !openElsewhere
          ? { kind: "view" }
          : { kind: "row", title: state.title }
      return place === "panel" || offered.window
        ? { kind: "view" }
        : { kind: "line", text: hostLines.unshowable, closes }
    case "unread":
      return { kind: "waiting", name: answer.name }
    case "missing":
    case "off":
    case "unshowable":
      return { kind: "line", text: hostLines[state.kind], closes }
  }
}

export function widgetTitle(answer: WidgetAnswer): string {
  if (!answer.registered) return "Unavailable"
  return answer.state.kind === "ready" ? answer.state.title : answer.name
}

export function widgetOrigin(answer: WidgetAnswer): string | undefined {
  return answer.registered && answer.state.kind === "ready"
    ? answer.state.origin
    : undefined
}

export function offersWindow(answer: WidgetAnswer, offered: OfferedPlaces): boolean {
  return answer.registered && answer.state.kind === "ready" && offered.window
}
