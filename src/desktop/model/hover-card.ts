export type HoverCard =
  | { readonly kind: "idle"; readonly warm: boolean }
  | {
      readonly kind: "wait" | "shown" | "parting"
      readonly at: string
      readonly warm: boolean
    }

export type HoverCardEvent =
  | { readonly kind: "enter"; readonly at: string; readonly front?: string }
  | { readonly kind: "elapse"; readonly at: string }
  | { readonly kind: "leave" }
  | { readonly kind: "part" }
  | { readonly kind: "stay" }
  | { readonly kind: "lapse"; readonly at: string }
  | { readonly kind: "cool" }
  | { readonly kind: "select" }
  | { readonly kind: "shut" }
  | { readonly kind: "gone"; readonly at: string }

export const hoverCardTimes = { tabDelayMs: 500, warmMs: 400 } as const

export const noCard: HoverCard = { kind: "idle", warm: false }

function closed(card: HoverCard): HoverCard {
  return card.kind === "idle" ? card : { kind: "idle", warm: card.warm }
}

export function stepCard(card: HoverCard, event: HoverCardEvent): HoverCard {
  switch (event.kind) {
    case "enter":
      if (event.at === event.front) return { kind: "idle", warm: card.warm }
      if (card.kind !== "idle" && card.at === event.at)
        return card.kind === "parting" ? { ...card, kind: "shown" } : card
      return { kind: card.warm ? "shown" : "wait", at: event.at, warm: card.warm }
    case "elapse":
      return card.kind === "wait" && card.at === event.at
        ? { kind: "shown", at: card.at, warm: true }
        : card
    case "part":
      if (card.kind === "wait") return closed(card)
      return card.kind === "shown" ? { ...card, kind: "parting" } : card
    case "stay":
      return card.kind === "parting" ? { ...card, kind: "shown" } : card
    case "lapse":
      return card.kind === "parting" && card.at === event.at ? closed(card) : card
    case "cool":
      return card.kind === "idle" && card.warm ? noCard : card
    case "leave":
    case "select":
      return closed(card)
    case "shut":
      return card.kind === "idle" && !card.warm ? card : noCard
    case "gone":
      return card.kind !== "idle" && card.at === event.at ? closed(card) : card
  }
}

export function shownAt(card: HoverCard): string | null {
  return card.kind === "shown" || card.kind === "parting" ? card.at : null
}

export function shownTab(
  card: HoverCard,
  front: string,
  open: ReadonlySet<string>,
): string | null {
  const at = shownAt(card)
  return at !== null && at !== front && open.has(at) ? at : null
}
