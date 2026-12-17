import type { Page } from "playwright"

export const FRAME_BUDGET_MS = 50

export type FrameStats = {
  readonly frames: number
  readonly p50Ms: number
  readonly p95Ms: number
  readonly maxDeltaMs: number
}

export function percentile(sorted: readonly number[], ratio: number): number {
  if (sorted.length === 0) return 0
  const index = Math.min(sorted.length - 1, Math.floor(sorted.length * ratio))
  return sorted[index] ?? 0
}

export async function measureFrames(
  page: Page,
  action: () => Promise<void>,
): Promise<FrameStats> {
  await page.evaluate(() => {
    const w = window as unknown as {
      __perfMonitor?: { active: boolean; stamps: number[] }
    }
    const monitor = { active: true, stamps: [] as number[] }
    w.__perfMonitor = monitor
    const tick = (ts: number) => {
      if (!monitor.active) return
      monitor.stamps.push(ts)
      requestAnimationFrame(tick)
    }
    requestAnimationFrame(tick)
  })
  try {
    await action()
    await page.evaluate(
      () =>
        new Promise<void>((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
        ),
    )
  } finally {
    await page.evaluate(() => {
      const w = window as unknown as {
        __perfMonitor?: { active: boolean; stamps: number[] }
      }
      if (w.__perfMonitor) w.__perfMonitor.active = false
    })
  }
  const stamps = await page.evaluate(() => {
    const w = window as unknown as {
      __perfMonitor?: { active: boolean; stamps: number[] }
    }
    return w.__perfMonitor?.stamps ?? []
  })
  const deltas: number[] = []
  for (let i = 1; i < stamps.length; i += 1) {
    deltas.push(stamps[i] - stamps[i - 1])
  }
  deltas.sort((a, b) => a - b)
  return {
    frames: stamps.length,
    p50Ms: percentile(deltas, 0.5),
    p95Ms: percentile(deltas, 0.95),
    maxDeltaMs: deltas.at(-1) ?? 0,
  }
}
