export type Handover<Page> =
  | { readonly kind: "none" }
  | { readonly kind: "offered"; readonly to: string }
  | { readonly kind: "held"; readonly to: string; readonly page: Page }

export type HandoverEvent<Page> =
  | { readonly kind: "offered"; readonly to: string }
  | { readonly kind: "withdrawn" }
  | { readonly kind: "released"; readonly page: Page }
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
      return step<Page>({ kind: "offered", to: event.to }, left)
    case "withdrawn":
      return step<Page>(noHandover, left)
    case "released":
      return now.kind === "offered"
        ? step<Page>({ kind: "held", to: now.to, page: event.page })
        : step<Page>(now, { close: event.page })
    case "claimed":
      return now.kind === "held" && now.to === event.by
        ? step<Page>(noHandover, { give: now.page })
        : step<Page>(now)
    case "lapsed":
      return now.kind === "held" && now.page === event.page
        ? step<Page>(noHandover, left)
        : step<Page>(now)
  }
}
