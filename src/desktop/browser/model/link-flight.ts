export type LinkFlight =
  | { readonly kind: "opening" }
  | { readonly kind: "open" }
  | { readonly kind: "leaving" }
  | { readonly kind: "gone"; readonly flies: boolean }

export type LinkFlightEvent =
  | { readonly kind: "landed" }
  | { readonly kind: "closeAsked"; readonly flies: boolean }
  | { readonly kind: "covered" }
  | { readonly kind: "uncovered" }

export const firstFlight = (flies: boolean): LinkFlight =>
  flies ? { kind: "opening" } : { kind: "open" }

export function stepFlight(flight: LinkFlight, event: LinkFlightEvent): LinkFlight {
  if (flight.kind === "gone") return flight
  switch (event.kind) {
    case "landed":
      return flight.kind === "opening" ? { kind: "open" } : flight
    case "closeAsked":
      if (flight.kind === "opening") return { kind: "gone", flies: event.flies }
      return flight.kind === "open" && event.flies
        ? { kind: "leaving" }
        : { kind: "gone", flies: false }
    case "covered":
      return flight.kind === "leaving" ? { kind: "gone", flies: true } : flight
    case "uncovered":
      return flight.kind === "leaving" ? { kind: "gone", flies: false } : flight
  }
}

export const pageMayDraw = (flight: LinkFlight): boolean =>
  flight.kind === "open" || flight.kind === "leaving"
