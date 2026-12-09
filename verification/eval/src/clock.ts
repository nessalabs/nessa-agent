import type { ClockHandle, ClockPage, ProcessSpec, WarpKind } from "./api.ts"
import type { Control } from "./control.ts"
import { realTimer, type Timer } from "./time.ts"

export function acknowledging(
  spec: ProcessSpec,
  control: Control,
  features: readonly string[],
): ProcessSpec {
  return {
    ...spec,
    env: { ...spec.env, NESSA_EVAL_CONTROL: control.dir, NESSA_EVAL_PROCESS: spec.name },
    async ready(child, abort) {
      const participant = { name: spec.name, child }
      control.register(participant)
      await spec.ready(child, abort)
      const ack = await control.caughtUp(participant, abort)
      const lacking = features.filter((feature) => !ack.features.includes(feature))
      if (lacking.length > 0)
        throw new Error(`${spec.name} was built without ${lacking.join(", ")}`)
    },
  }
}

export function simClock(control: Control, timer: Timer = realTimer()): ClockHandle {
  const pages: ClockPage[] = []
  let queue: Promise<void> = Promise.resolve()
  const serial = <T>(step: () => Promise<T>): Promise<T> => {
    const next = queue.then(step)
    queue = next.then(
      () => undefined,
      () => undefined,
    )
    return next
  }
  return {
    kind: "sim",
    warps: ["monotonic", "wall"],
    wallNow: () =>
      (timer.wallNow ? timer.wallNow() : timer.now()) + control.totals().wallMs,
    warp: (kind: WarpKind, ms: number) =>
      serial(async () => {
        const clock = control.warp(kind, ms)
        await control.everyone({ clock, faults: control.applied().faults })
        const moved = await Promise.allSettled(
          pages.map((page) => page.clock.fastForward(ms)),
        )
        const lost = pages.filter((_, at) => moved[at]?.status === "rejected")
        if (lost.length === 0) return
        pages.splice(0, pages.length, ...pages.filter((page) => !lost.includes(page)))
        throw new Error(
          `the ${kind} warp of ${ms} ms was applied, but ${lost.length} bridged page(s) could not follow and are no longer bridged: ${moved
            .flatMap((result) =>
              result.status === "rejected" ? [String(result.reason)] : [],
            )
            .join("; ")}`,
        )
      }),
    bridge: (page: ClockPage) =>
      serial(async () => {
        const { monoMs } = control.totals()
        if (monoMs > 0) await page.clock.fastForward(monoMs)
        pages.push(page)
      }),
  }
}
