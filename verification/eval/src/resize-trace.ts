import type { BrowserContext } from "playwright"

export function traceResizeLoops(): void {
  const Native = window.ResizeObserver
  if (!Native) return
  type Size = readonly [number, number]
  const live = new Set<Traced>()
  const named = (element: Element) =>
    `${element.tagName.toLowerCase()}.${element.getAttribute("class")?.slice(0, 80) ?? ""}`
  const sizeOf = (element: Element): Size => {
    const { width, height } = element.getBoundingClientRect()
    return [width, height]
  }
  class Traced extends Native {
    readonly made = new Error().stack?.split("\n").slice(0, 7).join(" < ") ?? ""
    readonly told = new Map<Element, Size | undefined>()
    constructor(callback: ResizeObserverCallback) {
      super((entries, observer) => {
        for (const { target } of entries) this.told.set(target, sizeOf(target))
        callback(entries, observer)
      })
      live.add(this)
    }
    observe(target: Element, options?: ResizeObserverOptions): void {
      if (!this.told.has(target)) this.told.set(target, undefined)
      live.add(this)
      super.observe(target, options)
    }
    unobserve(target: Element): void {
      this.told.delete(target)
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
      [...told].flatMap(([element, was]) => {
        const now = sizeOf(element)
        return was?.[0] === now[0] && was[1] === now[1]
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
