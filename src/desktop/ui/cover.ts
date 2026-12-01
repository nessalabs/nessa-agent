/**
 * A cover is a surface that stands over part of the window and hides it:
 * Settings, the Agents overview, the New channel flow, an item's full view
 * beside the rail, and the splash while the window connects. What it hides
 * stays mounted underneath — laid out, scrolled and typed into as it was — so
 * leaving the cover lays nothing out again.
 *
 * That keeps two surfaces painted in one place, so a cover's own motion must
 * never let the one underneath show through (CODING_STANDARDS.md, "Covers"):
 *
 * - A cover is opaque from its first painted frame. It never fades or slides
 *   itself in; what is inside it may. `styles.test.ts` holds every cover's
 *   root rules to that.
 * - What it covers moves with it. The covered region is marked here, inert
 *   and `data-covered`, and a FLIP (`split-panes/adapters/dom/flip.tsx`)
 *   slides it with its cover. `inert` alone means a column that has folded
 *   away, which a FLIP leaves where it lands.
 *
 * The see-through sampler (`verification/desktop/scripts/lib/see-through.mjs`)
 * checks both on every frame in a real browser.
 */

/** On a cover's root: the surface that hides what is beneath it. */
export const coverAttribute = "data-cover"

/** On what a cover hides: out of reach, and moved with its cover. */
export const coveredAttribute = "data-covered"

const covers = new WeakMap<HTMLElement, number>()

/**
 * Covers `region` and returns how to lift this cover. Two covers over one
 * region — the New channel flow opened while the Agents overview is up —
 * each lift their own: the region is uncovered when the last one lifts.
 */
export function coverRegion(region: HTMLElement): () => void {
  covers.set(region, (covers.get(region) ?? 0) + 1)
  region.setAttribute("inert", "")
  region.setAttribute(coveredAttribute, "")
  let lifted = false
  return () => {
    if (lifted) return
    lifted = true
    const left = (covers.get(region) ?? 1) - 1
    covers.set(region, left)
    if (left > 0) return
    region.removeAttribute("inert")
    region.removeAttribute(coveredAttribute)
  }
}
