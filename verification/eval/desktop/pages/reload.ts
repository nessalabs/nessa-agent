import type { Page, Request } from "playwright"
import { waitFor } from "../../src/index.ts"
import { realTimer } from "../../src/time.ts"

const QUIET_MS = 2_000

export async function reloadSettled(page: Page): Promise<void> {
  await page.waitForLoadState("networkidle")
  await page.reload()
}

export async function reloadWhole(page: Page, abort: AbortSignal): Promise<void> {
  const timer = realTimer()
  const open = new Set<Request>()
  let heardAt = timer.now()
  const began = (request: Request) => {
    open.add(request)
    heardAt = timer.now()
  }
  const ended = (request: Request) => {
    open.delete(request)
    heardAt = timer.now()
  }
  page.on("request", began).on("requestfinished", ended).on("requestfailed", ended)
  try {
    await reloadSettled(page)
    await waitFor(
      () => ({
        open: [...open].map((request) => request.url()),
        quietMs: timer.now() - heardAt,
      }),
      (now) => now.open.length === 0 && now.quietMs >= QUIET_MS,
      abort,
      "the window to have loaded all of its parts",
    )
  } finally {
    page.off("request", began).off("requestfinished", ended).off("requestfailed", ended)
  }
}
