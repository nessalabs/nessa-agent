import type { BrowserContext } from "playwright"

export function traceResizeLoops(): void {
  const Native = window.ResizeObserver
  if (!Native) return
  type Size = readonly [number, number]
  type Watched = { readonly box?: ResizeObserverBoxOptions; readonly was?: Size }
  const live = new Set<Traced>()
  const named = (element: Element) =>
    `${element.tagName.toLowerCase()}.${element.getAttribute("class")?.slice(0, 80) ?? ""}`
  const sizeOf = (element: Element, box?: ResizeObserverBoxOptions): Size => {
    const style = getComputedStyle(element)
    const edges = (names: readonly string[]) =>
      names.reduce(
        (sum, name) => sum + (parseFloat(style.getPropertyValue(name)) || 0),
        0,
      )
    const drawn = style.boxSizing === "border-box"
    const wanted = box === "border-box"
    const side = (length: string, names: readonly string[]) =>
      (parseFloat(length) || 0) +
      (wanted === drawn ? 0 : wanted ? edges(names) : -edges(names))
    const around = (first: string, last: string) => [
      `padding-${first}`,
      `padding-${last}`,
      `border-${first}-width`,
      `border-${last}-width`,
    ]
    return [
      side(style.width, around("left", "right")),
      side(style.height, around("top", "bottom")),
    ]
  }
  const reported = (entry: ResizeObserverEntry, box?: ResizeObserverBoxOptions): Size => {
    const border = box === "border-box" ? entry.borderBoxSize?.[0] : undefined
    return border
      ? [border.inlineSize, border.blockSize]
      : [entry.contentRect.width, entry.contentRect.height]
  }
  const apart = (one: Size, other: Size) =>
    one.some((side, at) => Math.abs(side - (other[at] ?? 0)) > 0.1)
  class Traced extends Native {
    readonly made = new Error().stack?.split("\n").slice(0, 7).join(" < ") ?? ""
    readonly told = new Map<Element, Watched>()
    constructor(callback: ResizeObserverCallback) {
      super((entries, observer) => {
        for (const entry of entries) {
          const watched = this.told.get(entry.target)
          if (watched)
            this.told.set(entry.target, { ...watched, was: reported(entry, watched.box) })
        }
        callback.call(observer, entries, observer)
      })
    }
    observe(target: Element, options?: ResizeObserverOptions): void {
      this.told.set(target, { box: options?.box })
      live.add(this)
      super.observe(target, options)
    }
    unobserve(target: Element): void {
      this.told.delete(target)
      if (this.told.size === 0) live.delete(this)
      super.unobserve(target)
    }
    disconnect(): void {
      this.told.clear()
      live.delete(this)
      super.disconnect()
    }
  }
  window.ResizeObserver = Traced
  window.addEventListener("error", ({ message }) => {
    if (!message.startsWith("ResizeObserver loop")) return
    const waiting = [...live].flatMap(({ made, told }) =>
      [...told].flatMap(([element, { box, was }]) => {
        const now = sizeOf(element, box)
        return was && !apart(was, now)
          ? []
          : [`${named(element)} ${was?.join("x") ?? "new"} to ${now.join("x")}, ${made}`]
      }),
    )
    console.error(
      `ResizeObserver still had to report: ${waiting.join("; ") || "nothing"}`,
    )
  })
}

export async function nameResizeLoops(context: BrowserContext): Promise<void> {
  await context.addInitScript(traceResizeLoops)
}
