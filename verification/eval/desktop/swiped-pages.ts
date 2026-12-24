import type { Page } from "playwright"
import { emit } from "./linked-pages.ts"

export interface SwipedPages {
  readonly at: number
  readonly taps: readonly string[]
  readonly held: boolean
}

export async function installHistory(
  page: Page,
  titles: readonly string[],
  at: number,
): Promise<void> {
  await page.evaluate(
    ([names, start]) => {
      type Answer = Record<string, unknown> | null
      type Action = { kind: string; url?: string }
      type Query = {
        kind: string
        direction?: string
        steps?: number
        url?: string
        tap?: string
        held?: boolean
      }
      const win = window as unknown as {
        __fakeBrowser: (key: string, action: Action) => Promise<Answer>
        __fakeBrowserEveryday: (query: Query) => Promise<Answer>
        __swiped: { at: number; taps: string[]; held: boolean }
      }
      const urlOf = (name: string) =>
        `https://${name.toLowerCase().replaceAll(" ", "-")}.test/`
      const swiped = { at: start, taps: [] as string[], held: false }
      win.__swiped = swiped
      const under = win.__fakeBrowser
      const signs: Record<string, number> = { back: -1, forward: 1 }
      win.__fakeBrowser = async (key, action) => {
        const sign = signs[action.kind]
        if (sign) swiped.at += sign
        const answer = await under(key, sign ? { kind: "read" } : action)
        const name = names[swiped.at]
        if (!answer || !name) return answer
        return {
          ...answer,
          url: urlOf(name),
          title: name,
          canGoBack: swiped.at > 0,
          canGoForward: swiped.at < names.length - 1,
        }
      }
      win.__fakeBrowserEveryday = async (query) => {
        const sign = signs[query.direction ?? ""] ?? 0
        if (query.kind === "trail") {
          const rows = []
          for (let row = swiped.at + sign; names[row]; row += sign)
            rows.push({ url: urlOf(names[row] ?? ""), title: names[row] })
          return { kind: "trail", rows }
        }
        if (query.kind === "leap") {
          const to = swiped.at + sign * (query.steps ?? 0)
          if (urlOf(names[to] ?? "") !== query.url)
            return { kind: "refused", message: "The tab has moved to another page" }
          swiped.at = to
          return { kind: "travel", url: null }
        }
        if (query.kind === "tap") swiped.taps.push(query.tap ?? "")
        if (query.kind === "holdSwipes") swiped.held = query.held === true
        return { kind: "ok" }
      }
    },
    [titles, at] as const,
  )
}

export const swipedPages = (page: Page): Promise<SwipedPages> =>
  page.evaluate(() => (window as unknown as { __swiped: SwipedPages }).__swiped)

export const swipe = (
  page: Page,
  key: string,
  fingers: "began" | "moved" | "lifted" | "cancelled",
  dx = 0,
  dy = 0,
): Promise<void> => emit(page, "nessa://browser-swipe", { key, fingers, dx, dy })

export async function drag(
  page: Page,
  key: string,
  dx: number,
  dy: number,
  steps = 10,
): Promise<void> {
  for (let step = 0; step < steps; step += 1) {
    await swipe(page, key, "moved", dx / steps, dy / steps)
    await page.evaluate(
      () => new Promise((resolve) => requestAnimationFrame(() => resolve(null))),
    )
  }
}

export interface DropFrame {
  readonly depth: number
  readonly arrow: {
    readonly left: number
    readonly right: number
    readonly shown: number
  }
}

export async function watchDrop(page: Page): Promise<() => Promise<DropFrame[]>> {
  await page.evaluate(() => {
    const seen: DropFrame[] = []
    const look = () => {
      const skin = document.querySelector<SVGPathElement>(".page-swipe-skin")
      const arrow = document.querySelector<SVGPathElement>(".page-swipe-arrow")
      const drop = document.querySelector<SVGSVGElement>(".page-swipe-drop")
      if (skin && arrow && drop && drop.style.opacity !== "0") {
        const [body, line] = [skin.getBBox(), arrow.getBBox()]
        seen.push({
          depth: body.x + body.width,
          arrow: {
            left: line.x,
            right: line.x + line.width,
            shown: Number(arrow.style.opacity),
          },
        })
      }
      requestAnimationFrame(look)
    }
    look()
    Object.assign(window, { __dropFrames: seen })
  })
  return () =>
    page.evaluate(() => (window as unknown as { __dropFrames: DropFrame[] }).__dropFrames)
}
