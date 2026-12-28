export const coverAttribute = "data-cover"

export const coveredAttribute = "data-under-cover"

const covers = new WeakMap<HTMLElement, number>()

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

export function underCover(element: Element | null): boolean {
  return element?.closest(`[${coveredAttribute}], [inert]`) != null
}

export interface Covering {
  reveal(): void
  release(): void
}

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
