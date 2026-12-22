import type { Page } from "playwright"

export const FRAME_BUDGET_MS = 50
export const LONG_TASK_BUDGET_MS = 250

export type FrameStats = {
  readonly frames: number
  readonly p50Ms: number
  readonly p95Ms: number
  readonly maxDeltaMs: number
  readonly longestTaskMs: number
}

type PerfMonitor = {
  active: boolean
  stamps: number[]
  longestTaskMs: number
  disconnect?: () => void
}

type PerfWindow = { __perfMonitor?: PerfMonitor }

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
    const monitor: PerfMonitor = { active: true, stamps: [], longestTaskMs: 0 }
    const observer = new PerformanceObserver((list) => {
      for (const task of list.getEntries())
        monitor.longestTaskMs = Math.max(monitor.longestTaskMs, task.duration)
    })
    observer.observe({ entryTypes: ["longtask"] })
    monitor.disconnect = () => observer.disconnect()
    ;(window as unknown as PerfWindow).__perfMonitor = monitor
    const tick = (ts: number) => {
      if (!monitor.active) return
      monitor.stamps.push(ts)
      requestAnimationFrame(tick)
    }
    requestAnimationFrame(tick)
  })
  let measured: { readonly stamps: readonly number[]; readonly longestTaskMs: number }
  try {
    await action()
    await page.evaluate(
      () =>
        new Promise<void>((resolve) =>
          requestAnimationFrame(() =>
            requestAnimationFrame(() => setTimeout(resolve, 0)),
          ),
        ),
    )
  } finally {
    measured = await page.evaluate(() => {
      const monitor = (window as unknown as PerfWindow).__perfMonitor
      if (!monitor) return { stamps: [], longestTaskMs: Number.NaN }
      monitor.active = false
      monitor.disconnect?.()
      return { stamps: monitor.stamps, longestTaskMs: monitor.longestTaskMs }
    })
  }
  const { stamps, longestTaskMs } = measured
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
    longestTaskMs,
  }
}
