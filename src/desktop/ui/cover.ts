/**
 * A cover is a surface that stands over part of the window and hides it:
 * Settings, the Agents overview, the New channel flow, a place's page
 * beside the sidebar, and the splash while the window connects. What it hides
 * stays mounted underneath — laid out, scrolled and typed into as it was — so
 * leaving the cover lays nothing out again.
 *
 * That keeps two surfaces painted in one place, so a cover's own motion must
 * never let the one underneath show through (CODING_STANDARDS.md, "Covers"):
 *
 * - A cover is opaque from its first painted frame. It never fades or slides
 *   itself in; what is inside it may. `styles.test.ts` holds every cover's
 *   root rules to that.
 * - What it covers moves with it, and is not painted. The covered region is
 *   marked here, inert and `data-under-cover`. A FLIP
 *   (`split-panes/adapters/dom/flip.tsx`) slides it with its cover — `inert`
 *   alone means a column that has folded away, which a FLIP leaves where it
 *   lands — and `layouts.css` skips painting what its panes and list hold.
 *   Size containment would drop those boxes, so each box's size is written
 *   first. What the skip does not lay out still resumes when the cover lifts;
 *   that resume is the close, and the boxes themselves stay put.
 *
 * The see-through sampler (`verification/desktop/scripts/lib/see-through.mjs`)
 * checks both on every frame in a real browser.
 */

/** On a cover's root: the surface that hides what is beneath it. */
export const coverAttribute = "data-cover"

/** On what a cover hides: out of reach, and moved with its cover. */
export const coveredAttribute = "data-under-cover"

const covers = new WeakMap<HTMLElement, number>()

/** The boxes `layouts.css` skips while covered. Their size has to be written before the skip. */
const skippedBoxes = ".workspace-pane-body, .workspace-list-scroll"

function rememberSkippedBoxes(region: HTMLElement) {
  for (const element of region.querySelectorAll<HTMLElement>(skippedBoxes)) {
    if (element.dataset.coverSize === "held") continue
    const width = element.offsetWidth
    const height = element.offsetHeight
    if (width <= 0 || height <= 0) continue
    element.dataset.coverSize = "held"
    element.style.containIntrinsicInlineSize = `${width}px`
    element.style.containIntrinsicBlockSize = `${height}px`
  }
}

function forgetSkippedBoxes(region: HTMLElement) {
  for (const element of region.querySelectorAll<HTMLElement>(
    `${skippedBoxes}[data-cover-size="held"]`,
  )) {
    element.style.containIntrinsicInlineSize = ""
    element.style.containIntrinsicBlockSize = ""
    delete element.dataset.coverSize
  }
}

/**
 * Whether `element` is under a cover now. A surface that listens on the
 * window, past `inert`, asks this before acting on a key: what a cover hides
 * takes no key, the window's or its own.
 */
export function underCover(element: Element | null): boolean {
  return element?.closest(`[${coveredAttribute}], [inert]`) != null
}

/** A region covered by one cover: shown again, then given back its keys. */
export interface Covering {
  /**
   * Paints the region again, as the cover lifts in the same commit: what it
   * holds is not painted while covered (`layouts.css`), so a later reveal
   * would show it empty for a frame.
   */
  reveal(): void
  /** Takes the region out of the cover's hold altogether: reveals it and lifts `inert`. */
  release(): void
}

/**
 * Covers `region`. Two covers over one region — the New channel flow opened
 * while the Agents overview is up — each lift their own: the region is shown
 * and released when the last one does.
 */
export function coverRegion(region: HTMLElement): Covering {
  covers.set(region, (covers.get(region) ?? 0) + 1)
  rememberSkippedBoxes(region)
  region.setAttribute("inert", "")
  region.setAttribute(coveredAttribute, "")
  let revealed = false
  let released = false
  const last = () => (covers.get(region) ?? 1) <= 1
  return {
    reveal() {
      if (revealed) return
      revealed = true
      if (!last()) return
      forgetSkippedBoxes(region)
      region.removeAttribute(coveredAttribute)
    },
    release() {
      if (released) return
      this.reveal()
      released = true
      const left = (covers.get(region) ?? 1) - 1
      covers.set(region, left)
      if (left > 0) return
      region.removeAttribute("inert")
    },
  }
}
