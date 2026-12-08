export type Rerun<S> = (steps: readonly S[]) => Promise<"reproduced" | "missed">

export type ShrinkLimits = {
  readonly reruns: number
  readonly tries: number
  readonly abort?: AbortSignal
}

export type Shrunk<S> = {
  readonly steps: readonly S[]
  readonly reruns: number
  readonly settled: boolean
  readonly reproduced: boolean
  readonly stopped: boolean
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
  let reproduced = false
  let stopped = false
  const done = (settled: boolean): Shrunk<S> => ({
    steps: best,
    reruns: spent,
    settled,
    reproduced,
    stopped,
  })
  const tryAll = async (candidate: readonly S[]): Promise<boolean | undefined> => {
    for (let tried = 0; tried < limits.tries; tried += 1) {
      if (out()) {
        stopped = limits.abort?.aborted === true || stopped
        return undefined
      }
      spent += 1
      if ((await rerun(candidate)) === "reproduced") return true
      if (limits.abort?.aborted === true) {
        stopped = true
        return undefined
      }
    }
    return false
  }
  if ((await tryAll(best)) !== true) return done(false)
  reproduced = true
  let size = Math.max(1, Math.ceil(best.length / 2))
  for (;;) {
    let kept = false
    let from = 0
    while (from < best.length) {
      const candidate = without(best, from, size)
      const held = await tryAll(candidate)
      if (held === undefined) return done(false)
      if (held) {
        best = candidate
        kept = true
      } else from += size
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
