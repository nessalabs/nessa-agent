export interface DefinitionNumbers {
  readonly version: number
  readonly turns: number
  readonly finished: number
  readonly stopped: number
  readonly failed: number
  readonly turnsLoaded: number
  readonly durationMs: number
  readonly turnsWithTokens: number
  readonly inputTokens: number
  readonly outputTokens: number
  readonly toolCalls: number
  readonly toolFailures: number
}

export const enoughTurns = 30

export const share = (part: number, of: number) => (of === 0 ? 0 : part / of)

export type Verdict = "too_few" | "same" | "better" | "worse"

export function failsComparedWith(
  now: DefinitionNumbers | undefined,
  before: DefinitionNumbers | undefined,
): Verdict {
  if (!now || !before || now.turns < enoughTurns || before.turns < enoughTurns)
    return "too_few"
  const both = share(now.failed + before.failed, now.turns + before.turns)
  const spread = Math.sqrt(both * (1 - both) * (1 / now.turns + 1 / before.turns))
  const apart = share(now.failed, now.turns) - share(before.failed, before.turns)
  if (spread === 0 || Math.abs(apart / spread) < 1.96) return "same"
  return apart < 0 ? "better" : "worse"
}

export const percent = (part: number) =>
  part > 0 && part < 0.01 ? "under 1%" : `${Math.round(part * 100)}%`

export function duration(ms: number): string {
  const seconds = Math.round(ms / 1000)
  return seconds < 60
    ? `${seconds}s`
    : `${Math.floor(seconds / 60)}m ${String(seconds % 60).padStart(2, "0")}s`
}

export function thousands(count: number): string {
  if (count < 1000) return String(Math.round(count))
  return `${(count / 1000).toFixed(count < 9950 ? 1 : 0)}k`
}

export interface ChangedLine {
  readonly sign: "+" | "-"
  readonly line: string
}

const mostSteps = 2_000

export function changedLines(before: string, after: string): readonly ChangedLine[] {
  const old = before.split("\n")
  const next = after.split("\n")
  let start = 0
  while (start < old.length && start < next.length && old[start] === next[start])
    start += 1
  let end = 0
  while (
    end < Math.min(old.length, next.length) - start &&
    old[old.length - 1 - end] === next[next.length - 1 - end]
  )
    end += 1
  const gone = old.slice(start, old.length - end)
  const come = next.slice(start, next.length - end)
  return (
    stepsBetween(gone, come) ?? [
      ...gone.map((line): ChangedLine => ({ sign: "-", line })),
      ...come.map((line): ChangedLine => ({ sign: "+", line })),
    ]
  )
}

function stepsBetween(
  gone: readonly string[],
  come: readonly string[],
): readonly ChangedLine[] | undefined {
  const most = Math.min(gone.length + come.length, mostSteps)
  const furthest = new Int32Array(2 * most + 3)
  const middle = most + 1
  const passed: Int32Array[] = []
  const isDown = (reached: Int32Array, at: number, k: number, step: number) =>
    k === -step || (k !== step && reached[at + k - 1] < reached[at + k + 1])
  for (let step = 0; step <= most; step += 1) {
    passed.push(furthest.slice(middle - step - 1, middle + step + 2))
    for (let k = -step; k <= step; k += 2) {
      let i = isDown(furthest, middle, k, step)
        ? furthest[middle + k + 1]
        : furthest[middle + k - 1] + 1
      while (i < gone.length && i - k < come.length && gone[i] === come[i - k]) i += 1
      furthest[middle + k] = i
      if (i < gone.length || i - k < come.length) continue
      const lines: ChangedLine[] = []
      let at = k
      for (let back = step; back > 0; back -= 1) {
        const reached = passed[back]
        const down = isDown(reached, back + 1, at, back)
        at += down ? 1 : -1
        const before = reached[back + 1 + at]
        lines.push(
          down
            ? { sign: "+", line: come[before - at] }
            : { sign: "-", line: gone[before] },
        )
      }
      return lines.reverse()
    }
  }
  return undefined
}

interface FileMark {
  readonly path: string
  readonly digest: string
}

export function changedFiles(
  before: readonly FileMark[],
  after: readonly FileMark[],
): readonly string[] {
  const old = new Map(before.map(({ path, digest }) => [path, digest]))
  const paths = after.filter(({ path, digest }) => old.get(path) !== digest)
  const kept = new Set(after.map(({ path }) => path))
  return [
    ...paths.map(({ path }) => path),
    ...before.filter(({ path }) => !kept.has(path)).map(({ path }) => path),
  ]
}
