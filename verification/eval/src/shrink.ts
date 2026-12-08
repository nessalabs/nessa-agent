export type Rerun<S> = (
  steps: readonly S[],
) => Promise<"reproduced" | "missed" | "stopped">

export type ShrinkLimits = {
  readonly reruns: number
  readonly tries: number
  readonly abort?: AbortSignal
}

export type Shrunk<S> = {
  readonly steps: readonly S[]
  readonly reruns: number
  readonly settled: boolean
}

function without<S>(steps: readonly S[], from: number, size: number): readonly S[] {
  return [...steps.slice(0, from), ...steps.slice(from + size)]
}

export async function shrink<S>(
  original: readonly S[],
  rerun: Rerun<S>,
  limits: ShrinkLimits,
): Promise<Shrunk<S>> {
  let best = original
  let spent = 0
  const out = () => spent >= limits.reruns || limits.abort?.aborted === true
  const done = (settled: boolean): Shrunk<S> => ({ steps: best, reruns: spent, settled })
  let size = Math.max(1, Math.ceil(best.length / 2))
  for (;;) {
    let kept = false
    for (let from = 0; from + size <= best.length && !kept; from += size) {
      const candidate = without(best, from, size)
      for (let tried = 0; tried < limits.tries; tried += 1) {
        if (out()) return done(false)
        spent += 1
        const outcome = await rerun(candidate)
        if (outcome === "stopped") return done(false)
        if (outcome === "reproduced") {
          best = candidate
          kept = true
          break
        }
      }
    }
    if (best.length === 0) return done(true)
    if (kept) {
      size = Math.min(size, Math.max(1, Math.ceil(best.length / 2)))
      continue
    }
    if (size === 1) return done(true)
    size = Math.max(1, Math.floor(size / 2))
  }
}
