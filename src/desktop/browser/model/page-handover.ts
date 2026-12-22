export type Handover<Page> =
  | { readonly kind: "none" }
  | { readonly kind: "offered"; readonly to: string; readonly from: string }
  | { readonly kind: "held"; readonly to: string; readonly page: Page }

export type HandoverEvent<Page> =
  | { readonly kind: "offered"; readonly to: string; readonly from: string }
  | { readonly kind: "withdrawn"; readonly from: string }
  | { readonly kind: "released"; readonly from: string; readonly page: Page }
  | { readonly kind: "claimed"; readonly by: string }
  | { readonly kind: "lapsed"; readonly page: Page }

export interface HandoverStep<Page> {
  readonly next: Handover<Page>
  readonly close: Page | null
  readonly give: Page | null
}

export const noHandover: Handover<never> = { kind: "none" }

function step<Page>(
  next: Handover<Page>,
  done: { close?: Page; give?: Page } = {},
): HandoverStep<Page> {
  return { next, close: done.close ?? null, give: done.give ?? null }
}

export function stepHandover<Page>(
  now: Handover<Page>,
  event: HandoverEvent<Page>,
): HandoverStep<Page> {
  const left = now.kind === "held" ? { close: now.page } : {}
  switch (event.kind) {
    case "offered":
      return step<Page>({ kind: "offered", to: event.to, from: event.from }, left)
    case "withdrawn":
      return now.kind === "offered" && now.from === event.from
        ? step<Page>(noHandover)
        : step<Page>(now)
    case "released":
      return now.kind === "offered" && now.from === event.from
        ? step<Page>({ kind: "held", to: now.to, page: event.page })
        : step<Page>(now, { close: event.page })
    case "claimed":
      if (now.kind === "none" || now.to !== event.by) return step<Page>(now)
      return step<Page>(noHandover, now.kind === "held" ? { give: now.page } : {})
    case "lapsed":
      return now.kind === "held" && now.page === event.page
        ? step<Page>(noHandover, left)
        : step<Page>(now)
  }
}
