export type CoverPicture = {
  readonly ask: number
  readonly generation: number
  readonly image: string
  readonly at: number
}

export type PageCover =
  | { readonly kind: "live"; readonly ask: number; readonly ready: CoverPicture | null }
  | {
      readonly kind: "asking"
      readonly ask: number
      readonly generation: number
      readonly ahead: boolean
    }
  | { readonly kind: "painting"; readonly ask: number; readonly picture: CoverPicture }
  | {
      readonly kind: "hiding"
      readonly ask: number
      readonly tries: number
      readonly picture: CoverPicture
    }
  | { readonly kind: "covered"; readonly ask: number; readonly picture: CoverPicture }
  | {
      readonly kind: "bare"
      readonly ask: number
      readonly tries: number
      readonly hidden: boolean
    }
  | {
      readonly kind: "revealing"
      readonly ask: number
      readonly tries: number
      readonly picture: CoverPicture | null
      readonly again: boolean
    }

export type PageCoverEvent =
  | {
      readonly kind: "over"
      readonly over: boolean
      readonly generation: number
      readonly now: number
    }
  | { readonly kind: "prepare"; readonly generation: number }
  | {
      readonly kind: "pictured"
      readonly ask: number
      readonly generation: number
      readonly image: string
      readonly now: number
    }
  | { readonly kind: "failed"; readonly ask: number }
  | { readonly kind: "painted"; readonly ask: number }
  | { readonly kind: "hidden"; readonly ask: number }
  | {
      readonly kind: "refused"
      readonly work: "hide" | "show"
      readonly ask: number
      readonly tries: number
    }
  | { readonly kind: "shown"; readonly ask: number; readonly generation: number }
  | { readonly kind: "moved"; readonly generation: number }
  | { readonly kind: "reset" }

export const pageCover = {
  readyMs: 1_500,
  askMs: 1_500,
  retryMs: 500,
} as const

export const liveCover: PageCover = { kind: "live", ask: 0, ready: null }

export type CoverWork =
  | { readonly kind: "snapshot"; readonly ask: number }
  | { readonly kind: "hide"; readonly ask: number; readonly tries: number }
  | { readonly kind: "show"; readonly ask: number; readonly tries: number }
  | { readonly kind: "none" }

export function stepCover(cover: PageCover, event: PageCoverEvent): PageCover {
  switch (event.kind) {
    case "reset":
      if (cover.kind === "covered") return cover
      return { kind: "live", ask: cover.ask + 1, ready: null }
    case "moved":
      if (cover.kind === "live")
        return cover.ready && cover.ready.generation !== event.generation
          ? { ...cover, ready: null }
          : cover
      if (cover.kind === "asking" || cover.kind === "painting")
        return {
          kind: "asking",
          ask: cover.ask + 1,
          generation: event.generation,
          ahead: cover.kind === "asking" && cover.ahead,
        }
      return cover
    case "prepare":
      return cover.kind === "live"
        ? {
            kind: "asking",
            ask: cover.ask + 1,
            generation: event.generation,
            ahead: true,
          }
        : cover
    case "over":
      return event.over ? overlayCame(cover, event) : overlayWent(cover)
    case "pictured": {
      if (cover.kind !== "asking" || event.ask !== cover.ask) return cover
      if (event.generation !== cover.generation) return cover
      const picture: CoverPicture = {
        ask: event.ask,
        generation: event.generation,
        image: event.image,
        at: event.now,
      }
      return cover.ahead
        ? { kind: "live", ask: cover.ask, ready: picture }
        : { kind: "painting", ask: cover.ask, picture }
    }
    case "failed":
      if (cover.kind === "painting" && event.ask === cover.ask)
        return { kind: "bare", ask: cover.ask, tries: 0, hidden: false }
      if (cover.kind !== "asking" || event.ask !== cover.ask) return cover
      return cover.ahead
        ? { kind: "live", ask: cover.ask, ready: null }
        : { kind: "bare", ask: cover.ask, tries: 0, hidden: false }
    case "painted":
      return cover.kind === "painting" && event.ask === cover.ask
        ? { kind: "hiding", ask: cover.ask, tries: 0, picture: cover.picture }
        : cover
    case "refused": {
      const work = coverWork(cover)
      if (
        work.kind !== event.work ||
        work.ask !== event.ask ||
        work.tries !== event.tries
      )
        return cover
      if (cover.kind !== "hiding" && cover.kind !== "bare" && cover.kind !== "revealing")
        return cover
      return { ...cover, tries: cover.tries + 1 }
    }
    case "hidden":
      if (event.ask !== cover.ask) return cover
      if (cover.kind === "hiding")
        return { kind: "covered", ask: cover.ask, picture: cover.picture }
      if (cover.kind === "bare" && !cover.hidden) return { ...cover, hidden: true }
      return cover
    case "shown":
      if (cover.kind !== "revealing" || event.ask !== cover.ask) return cover
      return cover.again
        ? {
            kind: "asking",
            ask: cover.ask + 1,
            generation: event.generation,
            ahead: false,
          }
        : { kind: "live", ask: cover.ask, ready: null }
  }
}

function overlayCame(
  cover: PageCover,
  event: { readonly generation: number; readonly now: number },
): PageCover {
  if (cover.kind === "live") {
    const ready = cover.ready
    if (
      ready &&
      ready.generation === event.generation &&
      event.now - ready.at < pageCover.readyMs
    )
      return {
        kind: "painting",
        ask: cover.ask + 1,
        picture: { ...ready, ask: cover.ask + 1 },
      }
    return {
      kind: "asking",
      ask: cover.ask + 1,
      generation: event.generation,
      ahead: false,
    }
  }
  if (cover.kind === "asking" && cover.ahead) return { ...cover, ahead: false }
  if (cover.kind === "revealing" && !cover.again) return { ...cover, again: true }
  return cover
}

function overlayWent(cover: PageCover): PageCover {
  switch (cover.kind) {
    case "asking":
      return cover.ahead ? cover : { ...cover, ahead: true }
    case "painting":
      return { kind: "live", ask: cover.ask, ready: cover.picture }
    case "hiding":
    case "covered":
      return {
        kind: "revealing",
        ask: cover.ask,
        tries: 0,
        picture: cover.picture,
        again: false,
      }
    case "bare":
      return { kind: "revealing", ask: cover.ask, tries: 0, picture: null, again: false }
    case "revealing":
      return cover.again ? { ...cover, again: false } : cover
    default:
      return cover
  }
}

export function coverWork(cover: PageCover): CoverWork {
  switch (cover.kind) {
    case "asking":
      return { kind: "snapshot", ask: cover.ask }
    case "hiding":
      return { kind: "hide", ask: cover.ask, tries: cover.tries }
    case "bare":
      return cover.hidden
        ? { kind: "none" }
        : { kind: "hide", ask: cover.ask, tries: cover.tries }
    case "revealing":
      return { kind: "show", ask: cover.ask, tries: cover.tries }
    default:
      return { kind: "none" }
  }
}

export function coverImage(cover: PageCover): string | null {
  switch (cover.kind) {
    case "painting":
    case "hiding":
    case "covered":
      return cover.picture.image
    case "revealing":
      return cover.picture?.image ?? null
    default:
      return null
  }
}

export function pageHidden(cover: PageCover): boolean {
  return cover.kind === "covered" || (cover.kind === "bare" && cover.hidden)
}

export function holdsOverlay(cover: PageCover): boolean {
  return (
    (cover.kind === "asking" && !cover.ahead) ||
    cover.kind === "painting" ||
    cover.kind === "hiding" ||
    (cover.kind === "bare" && !cover.hidden) ||
    (cover.kind === "revealing" && cover.again)
  )
}
