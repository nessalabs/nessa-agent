/**
 * The native page is drawn above the window's HTML, so a card, menu or dialog
 * over it would be hidden underneath. Before such an overlay can be seen, the
 * page is swapped for a full-size picture of itself and only then hidden, so
 * nothing on screen moves. When the overlay goes, the page is shown again
 * first and the picture is taken away after, so the slot is never empty.
 *
 * One reducer owns the swap for one browser surface. Each picture request is
 * numbered (`ask`) and stamped with the page's navigation generation; a reply
 * that is not the latest, or of an older generation, is dropped.
 */

export type CoverPicture = {
  readonly ask: number
  readonly generation: number
  readonly image: string
  readonly at: number
}

export type PageCover =
  /** The page is on screen and nothing is over it. `ready` was taken ahead. */
  | { readonly kind: "live"; readonly ask: number; readonly ready: CoverPicture | null }
  /**
   * A picture is being taken: for an overlay over the page, or ahead of one
   * (`ahead`), such as while the pointer rests on a tab.
   */
  | {
      readonly kind: "asking"
      readonly ask: number
      readonly generation: number
      readonly ahead: boolean
    }
  /** The picture is drawn under the page and is decoding. */
  | { readonly kind: "painting"; readonly ask: number; readonly picture: CoverPicture }
  /** The picture is painted; the page is being hidden. */
  | { readonly kind: "hiding"; readonly ask: number; readonly picture: CoverPicture }
  /** The page is hidden behind its own picture; overlays can be seen. */
  | { readonly kind: "covered"; readonly ask: number; readonly picture: CoverPicture }
  /** No picture could be taken; the page is hidden with nothing in its place. */
  | { readonly kind: "bare"; readonly ask: number; readonly hidden: boolean }
  /**
   * The overlay went; the page is being shown again over its picture.
   * `again`: an overlay came back meanwhile, so a new picture follows.
   */
  | {
      readonly kind: "revealing"
      readonly ask: number
      readonly picture: CoverPicture | null
      readonly again: boolean
    }

export type PageCoverEvent =
  /** An overlay intersects the page (true) or none does (false). */
  | {
      readonly kind: "over"
      readonly over: boolean
      readonly generation: number
      readonly now: number
    }
  /** Take a picture ahead of an overlay that is likely to come. */
  | { readonly kind: "prepare"; readonly generation: number }
  | {
      readonly kind: "pictured"
      readonly ask: number
      readonly generation: number
      readonly image: string
      readonly now: number
    }
  | { readonly kind: "failed"; readonly ask: number }
  /** The picture with this number is decoded and on screen. */
  | { readonly kind: "painted"; readonly ask: number }
  /** The native page was hidden (`place` with no bounds answered). */
  | { readonly kind: "hidden"; readonly ask: number }
  /** The native page was placed back on screen. */
  | { readonly kind: "shown"; readonly ask: number; readonly generation: number }
  /** The page moved to a new document. */
  | { readonly kind: "moved"; readonly generation: number }
  /** The surface left the front or its native page went away. */
  | { readonly kind: "reset" }

export const pageCover = {
  /** A picture taken ahead of an overlay stays usable this long. */
  readyMs: 1_500,
  /** An overlay waits at most this long for its picture. */
  askMs: 1_500,
} as const

export const liveCover: PageCover = { kind: "live", ask: 0, ready: null }

/** What the surface must do for the cover's state. */
export type CoverWork =
  | { readonly kind: "snapshot"; readonly ask: number }
  | { readonly kind: "hide"; readonly ask: number }
  | { readonly kind: "show"; readonly ask: number }
  | { readonly kind: "none" }

export function stepCover(cover: PageCover, event: PageCoverEvent): PageCover {
  switch (event.kind) {
    case "reset":
      return { kind: "live", ask: cover.ask + 1, ready: null }
    case "moved":
      if (cover.kind === "live")
        return cover.ready && cover.ready.generation !== event.generation
          ? { ...cover, ready: null }
          : cover
      if (cover.kind === "asking" || cover.kind === "painting")
        // The page changed before it was hidden: picture the new document.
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
      // The picture could not be drawn: hide the page with nothing in its place.
      if (cover.kind === "painting" && event.ask === cover.ask)
        return { kind: "bare", ask: cover.ask, hidden: false }
      if (cover.kind !== "asking" || event.ask !== cover.ask) return cover
      return cover.ahead
        ? { kind: "live", ask: cover.ask, ready: null }
        : { kind: "bare", ask: cover.ask, hidden: false }
    case "painted":
      return cover.kind === "painting" && event.ask === cover.ask
        ? { kind: "hiding", ask: cover.ask, picture: cover.picture }
        : cover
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
      // A new request number: a paint report still coming from an earlier
      // image of this same picture must not count for this one.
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
      // A picture already on its way is kept as one taken ahead.
      return cover.ahead ? cover : { ...cover, ahead: true }
    case "painting":
      return { kind: "live", ask: cover.ask, ready: cover.picture }
    case "hiding":
    case "covered":
      return { kind: "revealing", ask: cover.ask, picture: cover.picture, again: false }
    case "bare":
      // A hide may already be on its way: show the page again after it.
      return { kind: "revealing", ask: cover.ask, picture: null, again: false }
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
      return { kind: "hide", ask: cover.ask }
    case "bare":
      return cover.hidden ? { kind: "none" } : { kind: "hide", ask: cover.ask }
    case "revealing":
      return { kind: "show", ask: cover.ask }
    default:
      return { kind: "none" }
  }
}

/** The picture drawn in the page's slot, under or in place of the page. */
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

/** Whether the native page is meant to be off screen. */
export function pageHidden(cover: PageCover): boolean {
  return cover.kind === "covered" || (cover.kind === "bare" && cover.hidden)
}

/** An overlay over the page stays unseen while the page is still above it. */
export function holdsOverlay(cover: PageCover): boolean {
  return (
    (cover.kind === "asking" && !cover.ahead) ||
    cover.kind === "painting" ||
    cover.kind === "hiding" ||
    (cover.kind === "bare" && !cover.hidden) ||
    (cover.kind === "revealing" && cover.again)
  )
}
