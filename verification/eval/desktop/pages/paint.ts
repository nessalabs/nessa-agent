import type { Page } from "playwright"
import { pageNow, realTimer } from "../../src/time.ts"

type Paint = { at: number | null }
type PaintGlobals = { __evalPaint?: Paint; __evalSentAt?: number | null }

export type PageClock = { readonly offsetMs: number; readonly uncertaintyMs: number }

export async function pageClock(page: Page): Promise<PageClock> {
  const timer = realTimer()
  let best: PageClock | undefined
  for (let look = 0; look < 5; look += 1) {
    const start = timer.now()
    const there = await pageNow(page)
    const uncertaintyMs = (timer.now() - start) / 2
    if (best === undefined || uncertaintyMs < best.uncertaintyMs)
      best = { offsetMs: start + uncertaintyMs - there, uncertaintyMs }
  }
  return best as PageClock
}

export function watchPaint(page: Page, selector: string, marker: string): Promise<void> {
  return page.evaluate(
    ([rows, text]) => {
      const holder = window as unknown as PaintGlobals
      const paint: Paint = { at: null }
      holder.__evalPaint = paint
      const onScreen = () => {
        const row = Array.from(document.querySelectorAll(rows)).find((each) =>
          each.textContent?.includes(text),
        )
        if (!row?.checkVisibility({ opacityProperty: true, visibilityProperty: true }))
          return false
        const box = row.getBoundingClientRect()
        const [x, y] = [box.left + box.width / 2, box.top + box.height / 2]
        const hit = document.elementFromPoint(x, y)
        return hit !== null && (row.contains(hit) || hit.contains(row))
      }
      const look = (frame: number, before: boolean) => {
        if (holder.__evalPaint !== paint) return
        const now = onScreen()
        if (now && before) paint.at = frame
        else requestAnimationFrame((next) => look(next, now))
      }
      requestAnimationFrame((next) => look(next, false))
    },
    [selector, marker] as const,
  )
}

export const paintedAt = (page: Page) =>
  page.evaluate(() => (window as unknown as PaintGlobals).__evalPaint?.at ?? null)

export async function clickAt(
  page: Page,
  button: ReturnType<Page["locator"]>,
): Promise<number> {
  await button.evaluate((element) => {
    const holder = window as unknown as PaintGlobals
    holder.__evalSentAt = null
    element.addEventListener(
      "click",
      (event) => {
        holder.__evalSentAt = event.timeStamp
      },
      { once: true, capture: true },
    )
  })
  await button.click()
  const at = await page.evaluate(() => (window as unknown as PaintGlobals).__evalSentAt)
  if (typeof at !== "number") throw new Error("the click was not seen by the page")
  return at
}

export function percentile(values: readonly number[], share: number): number {
  const sorted = [...values].sort((left, right) => left - right)
  return sorted[Math.max(0, Math.ceil(sorted.length * share) - 1)] ?? Number.NaN
}
