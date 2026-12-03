export type TabCard =
  | { readonly kind: "idle"; readonly warm: boolean }
  | { readonly kind: "wait" | "shown"; readonly tab: string; readonly warm: boolean }

export type TabCardEvent =
  | { readonly kind: "enter"; readonly tab: string; readonly front: string }
  | { readonly kind: "elapse"; readonly tab: string }
  | { readonly kind: "leave" }
  | { readonly kind: "cool" }
  | { readonly kind: "select" }
  | { readonly kind: "gone"; readonly tab: string }

export const tabCard = { delayMs: 500, warmMs: 400 } as const

export const noCard: TabCard = { kind: "idle", warm: false }

export function stepCard(card: TabCard, event: TabCardEvent): TabCard {
  switch (event.kind) {
    case "enter":
      if (event.tab === event.front) return { kind: "idle", warm: card.warm }
      if (card.kind !== "idle" && card.tab === event.tab) return card
      return { kind: card.warm ? "shown" : "wait", tab: event.tab, warm: card.warm }
    case "elapse":
      return card.kind === "wait" && card.tab === event.tab
        ? { kind: "shown", tab: card.tab, warm: true }
        : card
    case "leave":
      return card.kind === "idle" ? card : { kind: "idle", warm: card.warm }
    case "cool":
      return card.kind === "idle" && card.warm ? noCard : card
    case "select":
      return card.kind === "idle" ? card : { kind: "idle", warm: card.warm }
    case "gone":
      return card.kind !== "idle" && card.tab === event.tab
        ? { kind: "idle", warm: card.warm }
        : card
  }
}

export function shownTab(
  card: TabCard,
  front: string,
  open: ReadonlySet<string>,
): string | null {
  return card.kind === "shown" && card.tab !== front && open.has(card.tab)
    ? card.tab
    : null
}
